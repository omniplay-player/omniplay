//! The YouTube pages of the browse window (Y-UI, REQ-YT-060 to 065, lead decision 199,
//! `docs/design/Y-UI.md`).
//!
//! - YouTube is a tab of the top bar of its own (`browse_home::Nav::YouTube`). It is not one of
//!   the services of the home page: the home sections, the pages 節目 / 電影 / 我的清單 and the
//!   search of the top bar never ask it (REQ-YT-060). The tab is in the bar only when the window
//!   has a `YtSource` (`browse::Options::youtube`): not on Windows.
//! - The page: a left list of 3 items (首頁, 訂閱, 播放清單) and the main area. 首頁 is 2 columns of
//!   cards with the text at the right of the picture, and its chips are under the left list
//!   (Y-HOME-STYLE, `docs/design/Y-HOME-STYLE.md`). 訂閱 is a grid of video cards, 播放清單 is a grid of playlists, a playlist is a grid of its videos,
//!   the search is a list of rows. Read only: no 訂閱 or 加入清單 button.
//! - The channel page (Y-CHANNEL, `browse_youtube_channel`, `docs/design/Y-CHANNEL.md`) is a grid
//!   page too, with a header of its own. A press on a channel name opens it over the page shown.
//! - Data: `YtSource`. The real one is `RealYt` (`youtube_catalog::Catalog`), the fake one is
//!   `FakeYt` (`browse --fake`, the `youtube-*.json` files). A request runs on a thread of its
//!   own; the reply comes back on a channel and wakes the UI. A reply for a page that was asked
//!   again is dropped (one generation per page).
//! - Thumbnails come from the poster cache of the window (`Art::texture`): a plain `GET` of the
//!   address in the answer, no cookie, no token.
//! - The state of a page is a text in the main area (REQ-YT-065): not logged in, no component,
//!   the protocol changed, no result, a network error.
//! - A click on a card only asks for the watch page (`Yt::opened`); the watch page is
//!   Y-UI-WATCH. Nothing is written to the play history here.
//! - Logs: `youtube ...` lines; never a search term, a cookie or an address.

use crate::browse_home;
use crate::browse_pagekeys::PageKey;
use crate::browse_youtube_channel::{self as channel, Channel, Head};
use crate::browse_youtube_watch::{self as watch, CommentsData, Watch, WatchData};
use crate::settings::{MembersOnly, Settings};
use crate::theme::youtube as st;
use yscroll::Scroll;
use crate::youtube_catalog::{self as yc, Continuation, Error, Kind as YcKind};
use crate::youtube_resume::{Positions, Served};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, TextureId, Vec2};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Instant;

pub type Res<T> = Result<T, Error>;

/// The text of a page that needs the login: subscriptions, playlists (REQ-YT-065 (1), REQ-YT-095).
pub const NOT_LOGGED_IN: &str = "登入後可用";
/// The line under the text above; the 登入 button is under the line.
pub const LOGIN_HINT: &str = "首頁、搜尋與播放不用登入";
/// The button of the text above: the browser login (REQ-MSV-081).
pub const LOGIN_BUTTON: &str = "登入";
/// The home has no recommendation of its own (REQ-YT-095): the text above the trending cards.
pub const NUDGE: &str = "這裡沒有推薦，可以先搜尋";
/// The notice above the page when the refresh of the login failed (REQ-YT-094). It does not
/// cover the cards.
pub const LOGIN_EXPIRED: &str = "登入已失效，可以重新登入";
pub const RELOGIN_BUTTON: &str = "重新登入";
const NOTICE_H: f32 = 40.0;
/// The protocol changed (REQ-YT-065 (3)).
pub const PROTOCOL_CHANGED: &str = "服務協定改變";
/// A page with no card (REQ-YT-065 (4)).
pub const NO_RESULT: &str = "沒有結果";
/// A page the service answered with no video (not a failure).
pub const EMPTY_FEED: &str = "這裡沒有影片";
/// The playlists page of an account with no playlist.
pub const EMPTY_LISTS: &str = "沒有播放清單";
/// A playlist whose videos are all for members, and hidden (REQ-YT-192).
pub const ONLY_MEMBERS: &str = "這個播放清單只有會員專屬影片";
/// The watch history is off, so the service has nothing to recommend.
pub const HISTORY_OFF: &str = "這裡沒有影片（觀看紀錄已關閉）";
/// The line under an empty page.
pub const EMPTY_HINT: &str = "可以用搜尋找影片";
/// A network or HTTP error.
pub const NETWORK_ERROR: &str = "無法連線 YouTube";
/// The key hint under a failed page.
pub const RETRY_HINT: &str = "按 F5 重試";
/// The line under the last card when there is no next page.
pub const END_OF_LIST: &str = "沒有更多影片";
/// The height of that line.
const END_H: f32 = 48.0;
/// So many next pages in a row without a card end the list.
const MAX_EMPTY_PAGES: u32 = 3;
/// The loading text.
pub const LOADING: &str = "載入中…";
/// The hint of the search page before a term is sent.
pub const SEARCH_HINT: &str = "輸入關鍵字，按 Enter 搜尋 YouTube";

/// One video of a card or a search row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct YtCard {
    pub video_id: String,
    pub title: String,
    pub channel: String,
    /// The id of the channel page. None: the name is no link (REQ-YT-170).
    pub channel_id: Option<String>,
    /// 0: no length (a live video): no badge.
    pub length_secs: u64,
    pub thumbnail: String,
    /// The text of the answer, as it is (`12 萬次觀看`). None: the answer has none.
    pub views: Option<String>,
    /// The text of the answer (`3 天前`).
    pub published: Option<String>,
    /// The description summary of a search row.
    pub summary: Option<String>,
    /// The second a card of the web page resumes at (REQ-YT-093). None: from 0.
    pub resume_secs: Option<u64>,
    /// The watched share of the progress bar, 0..=100. None: no bar.
    pub progress_pct: Option<u8>,
    /// The picture of the channel, drawn on the home only (REQ-YT-183). None: not drawn.
    pub avatar: Option<String>,
    /// For members of the channel only (REQ-YT-190).
    pub members_only: bool,
}

impl YtCard {
    /// The progress fields of the service, for `youtube_resume`.
    pub fn served(&self) -> Served {
        Served { resume_secs: self.resume_secs, progress_pct: self.progress_pct, length_secs: self.length_secs }
    }
}

/// The text under the title of a members-only card (REQ-YT-193 (a)).
pub const MEMBERS_LABEL: &str = "會員專屬";

/// The colour of the title of `c`, and the one of its other lines, which is `meta` on a card for
/// everyone.
pub(crate) fn card_colors(c: &YtCard, meta: Color32) -> (Color32, Color32) {
    if c.members_only { (st::MEMBERS_TITLE, st::MEMBERS_META) } else { (Color32::WHITE, meta) }
}

/// The shade over the picture of a members-only card.
pub(crate) fn shade(p: &egui::Painter, c: &YtCard, r: Rect, radius: f32) {
    if c.members_only {
        p.rect_filled(r, radius, st::MEMBERS_SHADE);
    }
}

/// The last line of a card in `color`: its views and age, after 會員專屬 on a members-only card.
pub(crate) fn stats_line(p: &egui::Painter, pos: Pos2, c: &YtCard, font: FontId, color: Color32, width: f32) {
    let mut job = egui::text::LayoutJob::default();
    if c.members_only {
        job.append(MEMBERS_LABEL, 0.0, egui::TextFormat::simple(font.clone(), st::MEMBERS_LABEL));
    }
    if let Some(t) = stats_text(c) {
        let t = if c.members_only { format!(" · {t}") } else { t };
        job.append(&t, 0.0, egui::TextFormat::simple(font, color));
    }
    if job.is_empty() {
        return;
    }
    job.wrap = egui::text::TextWrapping { max_width: width, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    p.galley(pos, p.layout_job(job), color);
}

/// The cards of `all` that are shown (REQ-YT-192).
pub fn shown_cards(all: &[YtCard], mode: MembersOnly) -> Vec<YtCard> {
    all.iter().filter(|c| mode == MembersOnly::Dim || !c.members_only).cloned().collect()
}

/// The saved choice for the members-only videos. A file that cannot be read: the default.
pub fn saved_members_only() -> MembersOnly {
    Settings::load(&crate::settings::file()).unwrap_or_default().members_only()
}

impl From<yc::Card> for YtCard {
    fn from(c: yc::Card) -> YtCard {
        let some = |t: String| Some(t).filter(|t| !t.is_empty());
        YtCard { video_id: c.video_id, title: c.title, channel: c.channel, channel_id: c.channel_id, length_secs: c.length_secs, thumbnail: c.thumbnail, views: some(c.views), published: some(c.published), summary: None, resume_secs: c.resume_secs, progress_pct: c.progress_pct, avatar: c.avatar, members_only: c.members_only }
    }
}

/// One playlist of the account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct YtPlaylist {
    pub id: String,
    pub title: String,
    /// None: the answer has no number of videos; no number is shown.
    pub count: Option<u64>,
    /// None: the answer has no picture; the box stays grey.
    pub thumbnail: Option<String>,
}

impl From<yc::PlaylistInfo> for YtPlaylist {
    fn from(p: yc::PlaylistInfo) -> YtPlaylist {
        YtPlaylist { id: p.id, title: p.title, count: p.count, thumbnail: p.thumbnail }
    }
}

/// The playlists of a page and the token of the next one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListPage {
    pub lists: Vec<YtPlaylist>,
    pub next: Option<Continuation>,
}

impl From<yc::PlaylistPage> for ListPage {
    fn from(p: yc::PlaylistPage) -> ListPage {
        ListPage { lists: p.lists.into_iter().map(YtPlaylist::from).collect(), next: p.next }
    }
}

/// The cards of a page and the token of the next one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    pub cards: Vec<YtCard>,
    pub next: Option<Continuation>,
    /// No card, and the service says the watch history is off.
    pub history_off: bool,
    /// The answer says `loggedOut` (REQ-YT-094). The cards are shown as they are.
    pub logged_out: bool,
    /// The home has no recommendation of its own: `NUDGE` is shown, `cards` are the trending ones.
    pub nudge: bool,
    /// The chips of the home (REQ-YT-130). Empty: no chip bar.
    pub chips: Vec<yc::Chip>,
    /// The Shorts shelves of the home (REQ-YT-200). Empty: none.
    pub shorts: Vec<YtShelf>,
}

/// One Shorts shelf of the home (`docs/design/Y-SHORTS-SHELF.md`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct YtShelf {
    /// The number of cards of its page before it, also the hidden ones (REQ-YT-201 (b)).
    pub before: usize,
    pub title: String,
    pub cards: Vec<YtShort>,
}

/// One card of a Shorts shelf.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct YtShort {
    pub card: YtCard,
    /// Empty: no badge.
    pub badge: String,
}

impl From<yc::ShortsShelf> for YtShelf {
    fn from(s: yc::ShortsShelf) -> YtShelf {
        YtShelf { before: s.before, title: s.title, cards: s.cards.into_iter().map(|c| YtShort { card: c.card.into(), badge: c.badge }).collect() }
    }
}

impl From<yc::CardPage> for Page {
    fn from(p: yc::CardPage) -> Page {
        Page { cards: p.cards.into_iter().map(YtCard::from).collect(), next: p.next, history_off: p.history_off, logged_out: p.logged_out, nudge: p.nudge, chips: p.chips, shorts: p.shorts.into_iter().map(YtShelf::from).collect() }
    }
}

/// What the pages ask for. The calls block: they run on a worker thread.
pub trait YtSource: Send + Sync {
    fn home(&self) -> Res<Page>;
    fn subscriptions(&self) -> Res<Page>;
    fn playlists(&self) -> Res<Vec<YtPlaylist>>;
    fn playlist(&self, id: &str) -> Res<Page>;
    fn search(&self, term: &str) -> Res<Page>;
    /// The next page of a page that gave `next`.
    fn more(&self, next: &Continuation) -> Res<Page>;
    /// The home cards of the chip with the token `token` (REQ-YT-130). A source whose home has no
    /// chip is never asked.
    fn chip(&self, _token: &str) -> Res<Page> {
        Err(Error::NotInstalled)
    }
    /// The top and the tabs of the channel `id` (REQ-YT-170). A source without channels says it is
    /// not installed.
    fn channel(&self, _id: &str) -> Res<yc::ChannelInfo> {
        Err(Error::NotInstalled)
    }
    /// The first page of a videos tab of `channel`; `more` gives the next one.
    fn channel_videos(&self, _tab: &yc::ChannelTab) -> Res<Page> {
        Err(Error::NotInstalled)
    }
    /// The first page of a playlists tab of `channel`.
    fn channel_playlists(&self, _tab: &yc::ChannelTab) -> Res<ListPage> {
        Err(Error::NotInstalled)
    }
    /// The next page of playlists.
    fn more_playlists(&self, _next: &Continuation) -> Res<ListPage> {
        Err(Error::NotInstalled)
    }
    /// `playlist` of a list of a channel page: public, no login needed (REQ-YT-170 (d)).
    fn channel_playlist(&self, id: &str) -> Res<Page> {
        self.playlist(id)
    }
    /// The description, chapters, related videos and the comment token of a video (Y-UI-WATCH).
    /// A source without a watch page says it is not installed.
    fn watch(&self, _video_id: &str) -> Res<WatchData> {
        Err(Error::NotInstalled)
    }
    /// `watch` of a video opened from the playlist `playlist` (REQ-YT-092): the answer has the
    /// playlist panel. A source without playlists answers as `watch`.
    fn watch_in(&self, video_id: &str, _playlist: Option<&str>) -> Res<WatchData> {
        self.watch(video_id)
    }
    /// `watch_in` and the texts of the web layout (REQ-YT-066..069), from the same one request.
    /// A source without them gives an empty `WatchMeta`.
    fn watch_full(&self, video_id: &str, playlist: Option<&str>) -> Res<(WatchData, yc::WatchMeta)> {
        Ok((self.watch_in(video_id, playlist)?, yc::WatchMeta::default()))
    }
    /// One page of comments (Y-UI-WATCH). Sent only after the user opened the comments.
    fn comments(&self, _token: &str) -> Res<CommentsData> {
        Err(Error::NotInstalled)
    }
    /// How the members-only videos are shown (REQ-YT-191).
    fn members_only(&self) -> MembersOnly {
        MembersOnly::default()
    }
    /// The file whose change means a new login (REQ-YT-094). None: no check.
    fn login_file(&self) -> Option<PathBuf> {
        None
    }
    /// Refresh the login once, on the calling (worker) thread (REQ-MSV-084). Ok: ask the page
    /// again. Err: the login is expired. The program has 1 try (`youtube_login::refresh_once`).
    fn refresh_login(&self) -> Res<()> {
        Err(Error::NotLoggedIn)
    }
    /// Start the browser login (`omniplay login youtube`). Does not block.
    fn start_login(&self) {}

    /// Starts the helper in the background when browse starts, so the first page does not wait
    /// for it (TD-YT-YTBG-PREWARM). A failure shows nothing: the first page tries again.
    fn start_prewarm(&self) {}
    /// A cookie file with a cookie exists. Without it `loggedOut` is the anonymous mode, not an
    /// expired login (REQ-YT-094): no refresh runs.
    fn has_cookie(&self) -> bool {
        true
    }
}

// ---------------------------------------------------------------------------------------------
// The real source

/// `youtube_catalog::Catalog` with the login cookie of `omniplay login youtube`.
///
/// No cookie file: the anonymous mode (REQ-YT-095). Home and search send no cookie; subscriptions
/// and playlists are `Error::NotLoggedIn` at once, with no request (REQ-YT-065 (1)). A cookie
/// whose refresh failed (REQ-YT-094) is not used either, until the file has other text; nor is
/// one without the login name (REQ-YT-251).
/// The catalog is made again when the cookie text changed (a login while the window runs).
pub struct RealYt {
    cookie_file: PathBuf,
    helper: PathBuf,
    cur: Mutex<Option<(Option<String>, Arc<yc::Catalog>)>>,
}

impl RealYt {
    /// `clientVersion` and the User-Agent come from the helper's `--client-info` (Y-CLIENT-INFO).
    /// A page without a `clientVersion` says 服務協定改變 and sends no request. The value is never
    /// taken from the environment (it is part of the identity, REQ-YT-020).
    pub fn production() -> RealYt {
        RealYt { cookie_file: crate::youtube_login::cookies_file(), helper: crate::youtube_bg::helper_path(), cur: Mutex::new(None) }
    }

    /// For tests: the files are given.
    pub fn with(cookie_file: PathBuf, helper: PathBuf) -> RealYt {
        RealYt { cookie_file, helper, cur: Mutex::new(None) }
    }

    fn cookie_text(&self) -> Option<String> {
        std::fs::read_to_string(&self.cookie_file).ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
    }

    fn catalog(&self) -> Res<Arc<yc::Catalog>> {
        // A cookie whose refresh failed is dead (shared with playback): the mode is anonymous.
        let cookie = self.cookie_text().filter(|c| !crate::youtube_login::is_dead(c) && crate::youtube_login::usable_or_log(c));
        let mut cur = self.cur.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((c, cat)) = cur.as_ref()
            && *c == cookie
        {
            return Ok(cat.clone());
        }
        let cfg = yc::Config { base_url: yc::ORIGIN.to_string(), helper: self.helper.clone(), cookie: cookie.clone() };
        let cat = Arc::new(yc::Catalog::new(cfg));
        *cur = Some((cookie, cat.clone()));
        Ok(cat)
    }
}

impl YtSource for RealYt {
    fn members_only(&self) -> MembersOnly {
        saved_members_only()
    }
    fn start_prewarm(&self) {
        if let Ok(cat) = self.catalog() {
            std::thread::spawn(move || cat.prewarm());
        }
    }
    fn refresh_login(&self) -> Res<()> {
        let before = self.cookie_text();
        match crate::youtube_login::refresh_once() {
            Ok(_) => {
                crate::youtube_login::clear_dead();
                Ok(())
            }
            Err(_) => {
                if let Some(b) = before {
                    crate::youtube_login::mark_dead(&b);
                }
                Err(Error::NotLoggedIn)
            }
        }
    }
    fn start_login(&self) {
        let res = std::env::current_exe().and_then(|exe| std::process::Command::new(exe).args(["login", "youtube"]).spawn());
        if res.is_err() {
            eprintln!("[youtube] relogin cannot start the login command");
        }
    }
    fn login_file(&self) -> Option<PathBuf> {
        Some(self.cookie_file.clone())
    }
    fn has_cookie(&self) -> bool {
        self.cookie_text().is_some()
    }
    fn home(&self) -> Res<Page> {
        self.catalog()?.home().map(Page::from)
    }
    fn subscriptions(&self) -> Res<Page> {
        self.catalog()?.subscriptions().map(Page::from)
    }
    fn playlists(&self) -> Res<Vec<YtPlaylist>> {
        let l = self.catalog()?.playlists()?;
        Ok(l.into_iter().map(YtPlaylist::from).collect())
    }
    fn playlist(&self, id: &str) -> Res<Page> {
        self.catalog()?.playlist(id).map(Page::from)
    }
    fn search(&self, term: &str) -> Res<Page> {
        self.catalog()?.search(term).map(Page::from)
    }
    fn more(&self, next: &Continuation) -> Res<Page> {
        let cat = self.catalog()?;
        let from = yc::CardPage { cards: Vec::new(), next: Some(next.clone()), history_off: false, logged_out: false, nudge: false, chips: Vec::new(), shorts: Vec::new() };
        Ok(cat.next_page(&from)?.map(Page::from).unwrap_or(Page { cards: Vec::new(), next: None, history_off: false, logged_out: false, nudge: false, chips: Vec::new(), shorts: Vec::new() }))
    }
    fn chip(&self, token: &str) -> Res<Page> {
        self.catalog()?.chip(token).map(Page::from)
    }
    fn channel(&self, id: &str) -> Res<yc::ChannelInfo> {
        self.catalog()?.channel(id)
    }
    fn channel_videos(&self, tab: &yc::ChannelTab) -> Res<Page> {
        self.catalog()?.channel_videos(tab).map(Page::from)
    }
    fn channel_playlists(&self, tab: &yc::ChannelTab) -> Res<ListPage> {
        self.catalog()?.channel_playlists(tab).map(ListPage::from)
    }
    fn more_playlists(&self, next: &Continuation) -> Res<ListPage> {
        self.catalog()?.more_playlists(next).map(ListPage::from)
    }
    fn channel_playlist(&self, id: &str) -> Res<Page> {
        self.catalog()?.channel_playlist(id).map(Page::from)
    }
    fn watch(&self, video_id: &str) -> Res<WatchData> {
        self.watch_in(video_id, None)
    }
    fn watch_in(&self, video_id: &str, playlist: Option<&str>) -> Res<WatchData> {
        self.watch_full(video_id, playlist).map(|(w, _)| w)
    }
    fn watch_full(&self, video_id: &str, playlist: Option<&str>) -> Res<(WatchData, yc::WatchMeta)> {
        let w = self.catalog()?.watch_in(video_id, playlist)?;
        let data = WatchData { description: w.description, chapters: w.chapters, related: w.related.cards.into_iter().map(YtCard::from).collect(), comments: w.comments, playlist: w.playlist };
        Ok((data, w.meta))
    }
    fn comments(&self, token: &str) -> Res<CommentsData> {
        let c = self.catalog()?.comments(token)?;
        Ok(CommentsData { comments: c.comments, next: c.next })
    }
}

// ---------------------------------------------------------------------------------------------
// The fake source

/// The variable that makes every call of the fake fail: `notlogged`, `notinstalled`, `protocol`,
/// `network`, or `empty` (every page has no card). `anon`: the pages of the account need the
/// login. `nudge` and `nudge-cards`: the home has the text 「這裡沒有推薦」. `nochips`: the home
/// has no chip bar.
pub const FAKE_STATE_ENV: &str = "NFVIEW_FAKE_YT_STATE";
/// The home file of the fake (`FakeYt::load` needs it).
pub const FAKE_HOME: &str = "youtube-home.json";

/// The files `youtube-*.json` of a `--fake` directory:
/// - `youtube-home.json`, `youtube-subscriptions.json`, `youtube-search.json`,
///   `youtube-playlist-<id>.json`: `{"cards": [card, ...], "next": "<token>"}`.
/// - `youtube-more-<token>.json`: the same, the page that `next` asks for.
/// - `youtube-home.json` also has `"chips": [{"text", "token", "selected"}, ...]`.
/// - `youtube-chips.json`: `{"<token>": {"cards", "next"}, ...}`, the cards of the chips.
/// - `youtube-playlists.json`: `{"playlists": [{"id", "title", "count", "thumbnail"}, ...]}`.
///
/// - `youtube-channel-<id>.json` (or `-default`): `{"name", "avatar", "handle", "facts": [...],
///   "subscribed", "tabs": [{"kind": "videos" or "playlists", "title", "params"}, ...]}`. The first
///   page of a tab is `youtube-<params>.json`, cards or playlists as above; playlists can have
///   `next` too.
///
/// A card: `id`, `title`, `channel`, `channel_id`, `length` (seconds), `thumbnail` (a file of the directory),
/// `members_only` (true or false), and `views`, `published`, `summary` when the answer has them. A card without `id`, `title` or
/// `thumbnail` is dropped; a file whose cards are all dropped is a changed protocol.
///
/// `youtube-home.json` can also have `"shorts": [{"row", "title", "cards": [...]}, ...]`: the Shorts
/// shelves; `row` is the number of rows of 2 videos before it. A card of a shelf has `id`, `title`, `thumbnail`, and `views`, `badge`, `members_only`.
///
/// `youtube-watch-<id>.json` (or `-default`) can also have the fields of `yc::WatchMeta`: `views`,
/// `date`, `relative_date`, `tags` (texts with `#`), `avatar`, `subscribers`, `subscribed`,
/// `comment_count`, `comment_sorts` (`[{"title", "token", "selected"}, ...]`), and `thumbnail` in a
/// chapter. An item of its `playlist` can have `members_only`. A comment of `youtube-comments-<token>.json` can have `avatar`, `by_channel`, `pinned`.
pub struct FakeYt {
    dir: PathBuf,
    state: Option<String>,
    members_only: MembersOnly,
}

impl FakeYt {
    /// None: the directory has no `youtube-home.json` (the window has no YouTube tab).
    pub fn load(dir: &Path) -> Option<FakeYt> {
        dir.join(FAKE_HOME).is_file().then(|| FakeYt { dir: dir.to_path_buf(), state: std::env::var(FAKE_STATE_ENV).ok().filter(|s| !s.is_empty()), members_only: MembersOnly::default() })
    }

    pub fn with_state(mut self, state: Option<&str>) -> FakeYt {
        self.state = state.map(str::to_string);
        self
    }

    /// The fake reads no settings file: the caller gives the choice (`browse --fake`: the saved one).
    pub fn with_members_only(mut self, mode: MembersOnly) -> FakeYt {
        self.members_only = mode;
        self
    }

    fn gate(&self) -> Res<bool> {
        match self.state.as_deref() {
            Some("notlogged") => Err(Error::NotLoggedIn),
            Some("notinstalled") => Err(Error::NotInstalled),
            Some("protocol") => Err(Error::ProtocolChanged("fake".into())),
            Some("network") => Err(Error::Network),
            Some("empty") => Ok(true),
            _ => Ok(false),
        }
    }

    /// The pages of the account in the state `anon`: the login is needed (REQ-YT-095).
    fn account(&self) -> Res<()> {
        if self.state.as_deref() == Some("anon") { Err(Error::NotLoggedIn) } else { Ok(()) }
    }

    fn read(&self, name: &str) -> Res<serde_json::Value> {
        let text = std::fs::read_to_string(self.dir.join(name)).map_err(|_| Error::ProtocolChanged(name.to_string()))?;
        serde_json::from_str(&text).map_err(|_| Error::ProtocolChanged(name.to_string()))
    }

    fn image(&self, path: &str) -> String {
        if path.contains("://") { path.to_string() } else { self.dir.join(path).to_string_lossy().into_owned() }
    }

    /// The optional picture `key` of `v`.
    fn picture(&self, v: &serde_json::Value, key: &str) -> Option<String> {
        v.get(key).and_then(|t| t.as_str()).filter(|t| !t.is_empty()).map(|t| self.image(t))
    }

    fn page(&self, name: &str) -> Res<Page> {
        if self.gate()? {
            return Ok(Page { cards: Vec::new(), next: None, history_off: false, logged_out: false, nudge: false, chips: Vec::new(), shorts: Vec::new() });
        }
        let v = self.read(name)?;
        self.page_of(&v)
    }

    /// The cards and the token of `{"cards": [...], "next": "..."}`.
    fn page_of(&self, v: &serde_json::Value) -> Res<Page> {
        let list = v.get("cards").and_then(|c| c.as_array()).ok_or_else(|| Error::ProtocolChanged("cards".into()))?;
        let text = |c: &serde_json::Value, k: &str| c.get(k).and_then(|t| t.as_str()).filter(|t| !t.is_empty()).map(str::to_string);
        let cards: Vec<YtCard> = list
            .iter()
            .filter_map(|c| {
                Some(YtCard {
                    video_id: text(c, "id")?,
                    title: text(c, "title")?,
                    channel: text(c, "channel").unwrap_or_default(),
                    channel_id: text(c, "channel_id"),
                    length_secs: c.get("length").and_then(|n| n.as_u64()).unwrap_or(0),
                    thumbnail: self.image(&text(c, "thumbnail")?),
                    views: text(c, "views"),
                    published: text(c, "published"),
                    summary: text(c, "summary"),
                    resume_secs: c.get("resume").and_then(|n| n.as_u64()),
                    progress_pct: c.get("progress").and_then(|n| n.as_u64()).map(|p| p.min(100) as u8),
                    avatar: self.picture(c, "avatar"),
                    members_only: c.get("members_only").and_then(|b| b.as_bool()).unwrap_or(false),
                })
            })
            .collect();
        if !list.is_empty() && cards.is_empty() {
            return Err(Error::ProtocolChanged("videoId".into()));
        }
        let dropped = list.len() - cards.len();
        if dropped > 0 {
            eprintln!("[browse] youtube fake dropped={dropped}");
        }
        let next = text(v, "next").map(|token| Continuation { kind: YcKind::Browse, token });
        let short = |c: &serde_json::Value| {
            let card = YtCard { video_id: text(c, "id")?, title: text(c, "title")?, channel: String::new(), channel_id: None, length_secs: 0, thumbnail: self.image(&text(c, "thumbnail")?), views: text(c, "views"), published: None, summary: None, resume_secs: None, progress_pct: None, avatar: None, members_only: c.get("members_only").and_then(|b| b.as_bool()).unwrap_or(false) };
            Some(YtShort { card, badge: text(c, "badge").unwrap_or_default() })
        };
        let shorts = v.get("shorts").and_then(|s| s.as_array()).into_iter().flatten().filter_map(|s| {
            let cards: Vec<YtShort> = s.get("cards")?.as_array()?.iter().filter_map(short).collect();
            (!cards.is_empty()).then(|| YtShelf { before: s.get("row").and_then(|n| n.as_u64()).unwrap_or(0) as usize * 2, title: text(s, "title").unwrap_or_default(), cards })
        });
        Ok(Page { cards, next, history_off: false, logged_out: false, nudge: false, chips: Vec::new(), shorts: shorts.collect() })
    }

    /// The playlists and the token of the file `name`.
    fn list_page(&self, name: &str) -> Res<ListPage> {
        if self.gate()? {
            return Ok(ListPage { lists: Vec::new(), next: None });
        }
        let v = self.read(name)?;
        let list = v.get("playlists").and_then(|c| c.as_array()).ok_or_else(|| Error::ProtocolChanged("playlists".into()))?;
        let text = |p: &serde_json::Value, k: &str| p.get(k).and_then(|t| t.as_str()).filter(|t| !t.is_empty()).map(str::to_string);
        let lists = list
            .iter()
            .filter_map(|p| Some(YtPlaylist { id: text(p, "id")?, title: text(p, "title")?, count: p.get("count").and_then(|n| n.as_u64()), thumbnail: self.picture(p, "thumbnail") }))
            .collect();
        Ok(ListPage { lists, next: text(&v, "next").map(|token| Continuation { kind: YcKind::Browse, token }) })
    }

    /// `name` can be a part of a file name.
    fn safe(name: &str, field: &str) -> Res<()> {
        let ok = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if ok { Ok(()) } else { Err(Error::ProtocolChanged(field.into())) }
    }

    /// `youtube-home.json` with its chips.
    fn home_page(&self) -> Res<Page> {
        let mut page = self.page(FAKE_HOME)?;
        if !matches!(self.state.as_deref(), Some("nochips" | "empty")) {
            let v = self.read(FAKE_HOME)?;
            let list = v.get("chips").and_then(|c| c.as_array());
            let text = |c: &serde_json::Value, k: &str| c.get(k).and_then(|t| t.as_str()).map(str::to_string);
            page.chips = list.into_iter().flatten().filter_map(|c| Some(yc::Chip { text: text(c, "text")?, token: text(c, "token"), selected: c.get("selected").and_then(|s| s.as_bool()).unwrap_or(false) })).collect();
        }
        Ok(page)
    }
}

impl YtSource for FakeYt {
    fn members_only(&self) -> MembersOnly {
        self.members_only
    }
    /// `youtube-cookies.txt` of the fake directory: touch it to log in again.
    fn login_file(&self) -> Option<PathBuf> {
        Some(self.dir.join("youtube-cookies.txt"))
    }
    /// The states `nudge` (no card) and `nudge-cards` (the cards of the file) show the text of
    /// REQ-YT-095.
    fn home(&self) -> Res<Page> {
        match self.state.as_deref() {
            Some("nudge") => Ok(Page { cards: Vec::new(), next: None, history_off: false, logged_out: false, nudge: true, chips: Vec::new(), shorts: Vec::new() }),
            Some("nudge-cards") => self.home_page().map(|p| Page { nudge: true, ..p }),
            _ => self.home_page(),
        }
    }
    fn chip(&self, token: &str) -> Res<Page> {
        self.gate()?;
        let v = self.read("youtube-chips.json")?;
        self.page_of(v.get(token).ok_or_else(|| Error::ProtocolChanged("chip".into()))?)
    }
    fn subscriptions(&self) -> Res<Page> {
        self.account()?;
        self.page("youtube-subscriptions.json")
    }
    fn playlists(&self) -> Res<Vec<YtPlaylist>> {
        self.account()?;
        self.list_page("youtube-playlists.json").map(|p| p.lists)
    }
    fn playlist(&self, id: &str) -> Res<Page> {
        self.account()?;
        self.channel_playlist(id)
    }
    fn channel_playlist(&self, id: &str) -> Res<Page> {
        FakeYt::safe(id, "playlist id")?;
        self.page(&format!("youtube-playlist-{id}.json"))
    }
    fn channel(&self, id: &str) -> Res<yc::ChannelInfo> {
        self.gate()?;
        FakeYt::safe(id, "channel id")?;
        let name = format!("youtube-channel-{id}.json");
        let v = self.read(if self.dir.join(&name).is_file() { &name } else { "youtube-channel-default.json" })?;
        let text = |v: &serde_json::Value, k: &str| v.get(k).and_then(|t| t.as_str()).filter(|t| !t.is_empty()).map(str::to_string);
        let list = |k: &str| v.get(k).and_then(|l| l.as_array()).cloned().unwrap_or_default();
        let kind = |k: &str| [yc::ChannelTabKind::Videos, yc::ChannelTabKind::Playlists].into_iter().find(|t| t.path() == k);
        Ok(yc::ChannelInfo {
            name: text(&v, "name"),
            avatar: self.picture(&v, "avatar"),
            handle: text(&v, "handle"),
            facts: list("facts").iter().filter_map(|f| f.as_str()).map(str::to_string).collect(),
            subscribed: v.get("subscribed").and_then(|b| b.as_bool()).unwrap_or(false) && self.account().is_ok(),
            tabs: list("tabs").iter().filter_map(|t| Some(yc::ChannelTab { kind: kind(&text(t, "kind")?)?, title: text(t, "title")?, browse_id: id.to_string(), params: text(t, "params")? })).collect(),
        })
    }
    fn channel_videos(&self, tab: &yc::ChannelTab) -> Res<Page> {
        FakeYt::safe(&tab.params, "params")?;
        self.page(&format!("youtube-{}.json", tab.params))
    }
    fn channel_playlists(&self, tab: &yc::ChannelTab) -> Res<ListPage> {
        FakeYt::safe(&tab.params, "params")?;
        self.list_page(&format!("youtube-{}.json", tab.params))
    }
    fn more_playlists(&self, next: &Continuation) -> Res<ListPage> {
        FakeYt::safe(&next.token, "continuation")?;
        self.list_page(&format!("youtube-more-{}.json", next.token))
    }
    fn search(&self, _term: &str) -> Res<Page> {
        self.page("youtube-search.json")
    }
    fn more(&self, next: &Continuation) -> Res<Page> {
        let safe = next.token.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if !safe {
            return Err(Error::ProtocolChanged("continuation".into()));
        }
        self.page(&format!("youtube-more-{}.json", next.token))
    }
    fn watch(&self, video_id: &str) -> Res<WatchData> {
        self.watch_in(video_id, None)
    }
    fn watch_in(&self, video_id: &str, playlist: Option<&str>) -> Res<WatchData> {
        self.watch_full(video_id, playlist).map(|(w, _)| w)
    }
    fn watch_full(&self, video_id: &str, playlist: Option<&str>) -> Res<(WatchData, yc::WatchMeta)> {
        self.gate()?;
        let safe = |t: &str| t.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if !safe(video_id) {
            return Err(Error::ProtocolChanged("videoId".into()));
        }
        let name = format!("youtube-watch-{video_id}.json");
        let v = if self.dir.join(&name).is_file() { self.read(&name)? } else { self.read("youtube-watch-default.json")? };
        let text = |k: &str| v.get(k).and_then(|t| t.as_str()).unwrap_or_default().to_string();
        let chapters = v
            .get("chapters")
            .and_then(|c| c.as_array())
            .map(|l| l.iter().filter_map(|c| Some(yc::Chapter { title: c.get("title")?.as_str()?.to_string(), start_secs: c.get("start")?.as_u64()?, thumbnail: self.picture(c, "thumbnail") })).collect())
            .unwrap_or_default();
        let related = match v.get("related") {
            Some(r) => self.page_of(r)?.cards,
            None => Vec::new(),
        };
        let comments = Some(text("comments")).filter(|t| !t.is_empty());
        // The playlist panel only for a video opened from a playlist, as the service answers.
        let playlist = playlist.and_then(|_| v.get("playlist")).and_then(|p| {
            let num = |k: &str| p.get(k).and_then(|n| n.as_u64()).map(|n| n as usize);
            let items = p.get("items")?.as_array()?.iter().filter_map(|i| Some(yc::PlaylistItem { video_id: i.get("id")?.as_str()?.to_string(), title: i.get("title").and_then(|t| t.as_str()).unwrap_or_default().to_string(), channel: String::new(), members_only: i.get("members_only").and_then(|b| b.as_bool()).unwrap_or(false) })).collect();
            Some(yc::PlaylistPos { current_index: num("index")?, total: num("total")?, infinite: p.get("infinite").and_then(|b| b.as_bool()).unwrap_or(false), items })
        });
        let some = |k: &str| Some(text(k)).filter(|t| !t.is_empty());
        let list = |k: &str| v.get(k).and_then(|l| l.as_array()).cloned().unwrap_or_default();
        let meta = yc::WatchMeta {
            views: some("views"),
            date: some("date"),
            relative_date: some("relative_date"),
            tags: list("tags").iter().filter_map(|t| t.as_str()).map(|t| yc::Tag { text: t.to_string(), query: t.to_string() }).collect(),
            description: yc::text_parts(&text("description")),
            channel: None,
            channel_avatar: self.picture(&v, "avatar"),
            channel_id: some("channel_id"),
            subscribers: some("subscribers"),
            subscribed: v.get("subscribed").and_then(|b| b.as_bool()).unwrap_or(false),
            comment_count: some("comment_count"),
            comment_sorts: list("comment_sorts")
                .iter()
                .filter_map(|s| Some(yc::CommentSort { title: s.get("title")?.as_str()?.to_string(), token: s.get("token")?.as_str()?.to_string(), selected: s.get("selected").and_then(|b| b.as_bool()).unwrap_or(false) }))
                .collect(),
        };
        Ok((WatchData { description: text("description"), chapters, related, comments, playlist }, meta))
    }
    fn comments(&self, token: &str) -> Res<CommentsData> {
        self.gate()?;
        if !token.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            return Err(Error::ProtocolChanged("continuation".into()));
        }
        let v = self.read(&format!("youtube-comments-{token}.json"))?;
        let list = v.get("comments").and_then(|c| c.as_array()).ok_or_else(|| Error::ProtocolChanged("comments".into()))?;
        let text = |c: &serde_json::Value, k: &str| c.get(k).and_then(|t| t.as_str()).unwrap_or_default().to_string();
        let comments = list.iter().map(|c| yc::Comment { author: text(c, "author"), text: text(c, "text"), published: text(c, "published"), likes: text(c, "likes"), avatar: self.picture(c, "avatar"), by_channel: c.get("by_channel").and_then(|b| b.as_bool()).unwrap_or(false), pinned: Some(text(c, "pinned")).filter(|t| !t.is_empty()) }).collect();
        let next = Some(text(&v, "next")).filter(|t| !t.is_empty());
        Ok(CommentsData { comments, next })
    }
}

// ---------------------------------------------------------------------------------------------
// State

/// A page of the window.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Sec {
    Home,
    Subs,
    Playlists,
    /// One playlist (its id).
    Playlist(String),
    Search,
    /// A channel page: the number of its `Layer`. The same channel can be open more than once.
    Channel(u64),
}

impl Sec {
    fn name(&self) -> &'static str {
        match self {
            Sec::Home => "home",
            Sec::Subs => "subscriptions",
            Sec::Playlists => "playlists",
            Sec::Playlist(_) => "playlist",
            Sec::Search => "search",
            Sec::Channel(_) => "channel",
        }
    }
}

/// The items of the left list, in order (REQ-YT-061).
pub const NAV: [(Sec, &str); 3] = [(Sec::Home, "首頁"), (Sec::Subs, "訂閱"), (Sec::Playlists, "播放清單")];

/// Why a page shows a text instead of cards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fail {
    NotLoggedIn,
    NotInstalled,
    Protocol,
    Network,
    /// The service answered with an HTTP error status.
    Http,
}

impl Fail {
    pub fn of(e: &Error) -> Fail {
        match e {
            Error::NotLoggedIn => Fail::NotLoggedIn,
            Error::NotInstalled => Fail::NotInstalled,
            Error::ProtocolChanged(_) => Fail::Protocol,
            Error::Network => Fail::Network,
            Error::Http(_) => Fail::Http,
        }
    }

    /// The text and the line under it.
    pub fn text(self) -> (&'static str, &'static str) {
        match self {
            Fail::NotLoggedIn => (NOT_LOGGED_IN, LOGIN_HINT),
            Fail::NotInstalled => (yc::NOT_INSTALLED_MSG, ""),
            Fail::Protocol => (PROTOCOL_CHANGED, RETRY_HINT),
            Fail::Network | Fail::Http => (NETWORK_ERROR, RETRY_HINT),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Fail::NotLoggedIn => "not-logged-in",
            Fail::NotInstalled => "not-installed",
            Fail::Protocol => "protocol-changed",
            Fail::Network => "network",
            Fail::Http => "http",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Load {
    Loading,
    Ready,
    Failed(Fail),
}

#[derive(Debug)]
struct SecState {
    load: Load,
    rev: u64,
    /// Every card of the answers, and the ones that are shown (`shown_cards`).
    all: Vec<YtCard>,
    cards: Vec<YtCard>,
    lists: Vec<YtPlaylist>,
    next: Option<Continuation>,
    /// The tokens of this load that have a reply: none of them is sent again (REQ-FML-040).
    answered: Vec<Continuation>,
    history_off: bool,
    /// The home has no recommendation of its own (`Page::nudge`).
    nudge: bool,
    /// The next page is on its way.
    more: bool,
    /// The next page failed: it is asked for again with F5 only.
    more_failed: bool,
    /// Next pages without a card, in a row.
    empty_pages: u32,
    focus: usize,
    /// The positions: `page` (Y-SCROLL-PARITY), and the `chips` of the home.
    scroll: Scroll<2>,
    /// The focused item comes into view at the next draw.
    reveal: bool,
    /// The page keys for the next draw, which knows the height of the page.
    page_keys: Vec<PageKey>,
    /// `step=skeleton` was logged for this request (REQ-YT-101).
    skeleton_logged: bool,
    /// The chips of the home (REQ-YT-130, 181). Empty: none.
    chips: Vec<yc::Chip>,
    /// The selected chip, and the one with the keyboard focus (`Zone::Chips`).
    chip: usize,
    chip_focus: usize,
    /// The chip with the focus comes into view at the next draw.
    chip_reveal: bool,
    /// The Shorts shelves of the home (REQ-YT-200).
    shelves: Vec<ShelfState>,
    /// The focus is on card `.1` of shelf `.0`, not on a video (`focus` keeps the last one).
    shelf_focus: Option<(usize, usize)>,
}

#[derive(Debug)]
struct ShelfState {
    shelf: YtShelf,
    /// The place of the shelf in `SecState::all`: the cards of the earlier pages, and the ones
    /// before it in its page. So it does not go above the videos of the earlier pages.
    at: usize,
    /// The videos before it that are shown.
    before: usize,
    /// The page that is drawn, from 0 (REQ-YT-202 (a)).
    page: usize,
    /// The cards that are shown (the members-only mode may hide some).
    visible: Vec<YtShort>,
    /// The cards that are drawn: the page `page` of `visible`.
    shown: Vec<YtShort>,
}

impl ShelfState {
    /// `all` has the cards of the page of the shelf, from `start`.
    fn new(shelf: YtShelf, start: usize, all: &[YtCard], mode: MembersOnly) -> ShelfState {
        let mut s = ShelfState { at: start + shelf.before, shelf, before: 0, page: 0, visible: Vec::new(), shown: Vec::new() };
        s.show(all, mode);
        s
    }

    fn show(&mut self, all: &[YtCard], mode: MembersOnly) {
        self.before = all.iter().take(self.at).filter(|c| mode == MembersOnly::Dim || !c.members_only).count();
        self.visible = self.shelf.cards.iter().filter(|c| mode == MembersOnly::Dim || !c.card.members_only).cloned().collect();
        self.turn(self.page);
    }

    /// The pages of the cards that are shown.
    fn pages(&self) -> usize {
        yc::shorts_pages(self.visible.len())
    }

    /// Draw page `page`, or the last one when there are fewer (REQ-YT-202 (a)). No request.
    fn turn(&mut self, page: usize) {
        self.page = page.min(self.pages().saturating_sub(1));
        self.shown = self.visible[yc::shorts_range(self.visible.len(), self.page)].to_vec();
    }
}

/// One line of a page: a row of cards, or a Shorts shelf.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Line {
    Cards { start: usize, len: usize },
    Shelf(usize),
}

/// The lines of `n` cards in `cols` columns with `shelves`. A shelf comes after the row with
/// the last video before it (REQ-YT-201 (b), (c)).
fn lines(n: usize, cols: usize, shelves: &[ShelfState]) -> Vec<Line> {
    let rows = n.div_ceil(cols);
    let mut at: Vec<(usize, usize)> = shelves
        .iter()
        .enumerate()
        .filter(|(_, s)| !s.shown.is_empty())
        .map(|(k, s)| (s.before.div_ceil(cols).min(rows), k))
        .collect();
    at.sort_unstable();
    let mut at = at.into_iter().peekable();
    let mut out = Vec::new();
    for row in 0..=rows {
        while let Some((_, k)) = at.next_if(|(r, _)| *r == row) {
            out.push(Line::Shelf(k));
        }
        if row < rows {
            out.push(Line::Cards { start: row * cols, len: cols.min(n - row * cols) });
        }
    }
    out
}

/// The line with the focus, and the column in it.
fn line_of(lines: &[Line], focus: usize, shelf: Option<(usize, usize)>) -> (usize, usize) {
    let found = lines.iter().enumerate().find_map(|(i, l)| match (*l, shelf) {
        (Line::Shelf(k), Some((on, col))) if k == on => Some((i, col)),
        (Line::Cards { start, len }, None) if (start..start + len).contains(&focus) => Some((i, focus - start)),
        _ => None,
    });
    found.unwrap_or((0, 0))
}

/// The panes of `SecState::scroll`.
const PAGE: usize = 0;
const CHIPS: usize = 1;

impl SecState {
    fn new(rev: u64) -> SecState {
        SecState { load: Load::Loading, rev, all: Vec::new(), cards: Vec::new(), lists: Vec::new(), next: None, answered: Vec::new(), history_off: false, nudge: false, more: false, more_failed: false, empty_pages: 0, focus: 0, scroll: Scroll::new(["page", "chips"]), reveal: false, page_keys: Vec::new(), skeleton_logged: false, chips: Vec::new(), chip: 0, chip_focus: 0, chip_reveal: false, shelves: Vec::new(), shelf_focus: None }
    }

    /// The cards go and the page loads again as `rev`: the chips, their selection and their
    /// position stay (REQ-YT-131).
    fn restart(&mut self, rev: u64) {
        let old = std::mem::replace(self, SecState::new(rev));
        (self.chips, self.chip, self.chip_focus, self.chip_reveal) = (old.chips, old.chip, old.chip_focus, old.chip_reveal);
        self.scroll.take_pane(CHIPS, old.scroll);
    }

    /// Take the token of a next page. `s.next` is still the token that asked for it. The reason
    /// when the list ends although the page has a token (no endless requests).
    fn take_next(&mut self, empty: bool, next: Option<Continuation>) -> Option<&'static str> {
        self.empty_pages = if empty { self.empty_pages + 1 } else { 0 };
        self.answered.extend(self.next.take());
        let stop = match &next {
            None => None,
            Some(n) if self.answered.contains(n) => Some("same-token"),
            Some(_) if self.empty_pages >= MAX_EMPTY_PAGES => Some("empty-pages"),
            Some(_) => None,
        };
        self.next = next.filter(|_| stop.is_none());
        stop
    }

    /// All the videos are there: no next page, and at least one card. Not for the playlists page.
    fn ended(&self) -> bool {
        self.load == Load::Ready && self.next.is_none() && !self.more && !self.cards.is_empty()
    }

    /// The members-only cards are shown another way: the focus stays on its card when it is shown.
    fn show_members(&mut self, mode: MembersOnly) {
        let on = self.cards.get(self.focus).map(|c| c.video_id.clone());
        self.cards = shown_cards(&self.all, mode);
        self.shelves.iter_mut().for_each(|s| s.show(&self.all, mode));
        self.shelf_focus = None;
        self.focus = self.cards.iter().position(|c| Some(&c.video_id) == on.as_ref()).unwrap_or(0);
    }

    /// The items: a page has cards or playlists, never both.
    fn len(&self) -> usize {
        self.cards.len() + self.lists.len()
    }

    /// A shelf has a card to show.
    fn has_shelf(&self) -> bool {
        self.shelves.iter().any(|s| !s.shown.is_empty())
    }

    /// Nothing to stand on and nothing to draw.
    fn is_empty(&self) -> bool {
        self.len() == 0 && !self.has_shelf()
    }
}

/// Where the keyboard focus is (the top bar is the model's: `Focus::Nav`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    /// An item of the left list.
    Nav(usize),
    /// An item of the main area (`SecState::focus`).
    Grid,
    /// A chip of the home, under the left list (`SecState::chip_focus`).
    Chips,
    /// An item of the header of a channel page.
    Head(Head),
}

/// The keys of the pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Esc,
    Retry,
    Search,
    /// `Page Up`, `Page Down`, `Home`, `End` (REQ-PLAY-079).
    Page(PageKey),
}

/// What a key did that the window has to act on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyOut {
    None,
    /// `↑` from the first line: the focus goes to the top bar.
    Bar,
}

enum Data {
    Page(Page),
    Lists(ListPage),
    Channel(yc::ChannelInfo),
}

/// An open channel page and what is under it (REQ-YT-174).
struct Layer {
    id: u64,
    channel: Channel,
    /// The other tabs that were loaded, by their index: their cards, position and focus.
    parked: HashMap<usize, SecState>,
    /// The page it was opened from, with its focus and its watch page.
    from: Sec,
    zone: Zone,
    watch: Option<Watch>,
}

struct Reply {
    sec: Sec,
    rev: u64,
    ask: Ask,
    res: Res<Data>,
}

/// What a request of a page is for.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Ask {
    /// The page itself.
    First,
    /// Its next page.
    More(Continuation),
    /// The cards of the chip with this token (the home).
    Chip(String),
}

/// The geometry of a card grid in a main area `main_w` wide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub cols: usize,
    pub card_w: f32,
    pub thumb_h: f32,
    pub row_h: f32,
}

pub fn metrics(main_w: f32) -> Metrics {
    let room = (main_w - 2.0 * st::PAD).max(st::CARD_MIN_W);
    let cols = (((room + st::GAP) / (st::CARD_MIN_W + st::GAP)).floor() as usize).max(1);
    let card_w = ((room - st::GAP * (cols as f32 - 1.0)) / cols as f32).floor();
    let thumb_h = (card_w * 9.0 / 16.0).round();
    Metrics { cols, card_w, thumb_h, row_h: thumb_h + st::TEXT_H + st::ROW_GAP }
}

/// The left list of the home and its chips (REQ-YT-181), and the cards of the home (REQ-YT-180):
/// `docs/design/Y-HOME-STYLE.md`. The colours are the ones of `theme::youtube`.
pub mod home {
    use super::*;

    /// The left list. The other pages keep `st::NAV_W`.
    pub const NAV_W: f32 = 260.0;
    /// A chip: its height, its text, the space at the left and the right of the text.
    pub const CHIP_H: f32 = 44.0;
    pub const FONT_CHIP: f32 = 16.0;
    pub const CHIP_PAD: f32 = 18.0;
    /// The space above the line over the chips, under it, and under the last chip.
    pub const CHIPS_GAP: f32 = 12.0;

    /// The main area in a window 1920 wide: the sizes below are for it.
    const FULL_W: f32 = 1920.0 - NAV_W;
    /// Below this main width there is one column.
    pub const TWO_COLS_W: f32 = 900.0;
    const PAD: f32 = 48.0;
    const COL_GAP: f32 = 48.0;
    const THUMB_W: f32 = 340.0;
    const TEXT_GAP: f32 = 22.0;
    /// The picture grows with a wider window up to this much.
    const MAX_GROW: f32 = 1.5;
    /// The space over the first row and between two rows, for every width.
    pub const ROW_GAP: f32 = 36.0;

    /// The channel picture and the space at its right.
    pub const AVATAR: f32 = yc::CARD_AVATAR as f32;
    pub const AVATAR_GAP: f32 = 12.0;
    pub const FONT_TITLE: f32 = 20.0;
    pub const TITLE_LINE_H: f32 = 30.0;
    pub const TITLE_ROWS: usize = 3;
    pub const TITLE_GAP: f32 = 10.0;
    pub const FONT_META: f32 = 16.0;
    pub const META_LINE_H: f32 = 26.0;
    /// The space over the text, and the whole text: a card is at least this high.
    pub const TEXT_TOP: f32 = 2.0;
    pub const TEXT_H: f32 = TEXT_TOP + TITLE_ROWS as f32 * TITLE_LINE_H + TITLE_GAP + 2.0 * META_LINE_H;

    /// The geometry of the cards in a main area. `row_h`: from the top of a row to the next one.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Cards {
        pub cols: usize,
        pub pad: f32,
        pub card_w: f32,
        pub col_gap: f32,
        pub thumb: Vec2,
        pub text_gap: f32,
        pub row_h: f32,
    }

    pub fn cards(main_w: f32) -> Cards {
        let two = main_w >= TWO_COLS_W;
        // One column is as a column of the narrowest window with two.
        let k = main_w / if two { FULL_W } else { TWO_COLS_W };
        let less = k.min(1.0);
        let (pad, col_gap) = ((PAD * less).round(), (COL_GAP * less).round());
        let cols = if two { 2 } else { 1 };
        let card_w = ((main_w - 2.0 * pad - col_gap * (cols - 1) as f32) / cols as f32).floor().max(120.0);
        let w = (THUMB_W * if two { k.min(MAX_GROW) } else { less }).round();
        let thumb = Vec2::new(w, (w * 9.0 / 16.0).round());
        Cards { cols, pad, card_w, col_gap, thumb, text_gap: (TEXT_GAP * less).round(), row_h: thumb.y.max(TEXT_H) + ROW_GAP }
    }

    /// The bold face of the UI font when it is installed, else the regular one.
    pub fn bold(ctx: &egui::Context, size: f32) -> FontId {
        let name = egui::FontFamily::Name(crate::subs_render::FAMILY_BOLD.into());
        if ctx.fonts(|f| f.definitions().families.contains_key(&name)) { FontId::new(size, name) } else { FontId::proportional(size) }
    }

    /// The title at `pos`, at most `TITLE_ROWS` rows. Returns its height.
    pub fn title(ui: &egui::Ui, p: &egui::Painter, pos: Pos2, text: &str, color: Color32, width: f32) -> f32 {
        let format = egui::TextFormat { line_height: Some(TITLE_LINE_H), ..egui::TextFormat::simple(bold(ui.ctx(), FONT_TITLE), color) };
        let mut job = egui::text::LayoutJob::single_section(text.to_string(), format);
        job.wrap = egui::text::TextWrapping { max_width: width, max_rows: TITLE_ROWS, break_anywhere: false, overflow_character: Some('…') };
        let g = p.layout_job(job);
        let h = g.size().y;
        p.galley(pos, g, color);
        h
    }

    /// The channel picture of a card, or a grey circle while it is not there (REQ-YT-183 (e)).
    pub fn avatar(p: &egui::Painter, at: Pos2, tex: Option<TextureId>) {
        let r = Rect::from_min_size(at, Vec2::splat(AVATAR));
        match tex {
            Some(t) => browse_home::rounded_image(p, t, r, AVATAR / 2.0),
            None => {
                p.circle_filled(r.center(), AVATAR / 2.0, st::THUMB_BG);
            }
        }
    }
}

/// The Shorts shelf of the home (`docs/design/Y-SHORTS-SHELF.md`). The text sizes and the colours
/// are the ones of `theme::youtube`.
pub mod shorts {
    use super::*;

    /// The cards of one page of a shelf (REQ-YT-202 (a)).
    pub const COUNT: usize = yc::SHORTS_PAGE;
    pub const GAP: f32 = 16.0;
    /// The title line of the shelf, and its text.
    pub const HEAD_H: f32 = 40.0;
    pub const FONT_HEAD: f32 = 20.0;
    /// The page arrows at the right of the title line: size, and the space between them.
    pub const ARROW: f32 = 32.0;
    pub const ARROW_GAP: f32 = 8.0;
    /// Under the picture: the space, 2 title lines, the space, the views line.
    pub const TEXT_TOP: f32 = 8.0;
    pub const META_TOP: f32 = 4.0;
    pub const TEXT_H: f32 = TEXT_TOP + 2.0 * st::TITLE_LINE_H + META_TOP + st::META_LINE_H;

    /// The geometry in a shelf `width` wide.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Shelf {
        pub card_w: f32,
        pub thumb_h: f32,
        pub height: f32,
    }

    pub fn shelf(width: f32) -> Shelf {
        let card_w = ((width - GAP * (COUNT - 1) as f32) / COUNT as f32).floor().max(40.0);
        let thumb_h = (card_w * 1.5).round();
        Shelf { card_w, thumb_h, height: HEAD_H + thumb_h + TEXT_H }
    }

    /// The previous and the next arrow of a shelf whose right edge is `right` and whose title
    /// line starts at `top` (REQ-YT-202 (a)).
    pub fn arrows(right: f32, top: f32) -> [Rect; 2] {
        let y = top + (HEAD_H - ARROW) / 2.0;
        let next = Rect::from_min_size(Pos2::new(right - ARROW, y), Vec2::splat(ARROW));
        let prev = next.translate(Vec2::new(-ARROW - ARROW_GAP, 0.0));
        [prev, next]
    }

    /// The part of a picture of `size` pixels that fills a box of 2:3: the middle of it.
    pub fn crop(size: [usize; 2]) -> Rect {
        let full = Rect::from_min_size(Pos2::ZERO, Vec2::splat(1.0));
        let (w, h) = (size[0] as f32, size[1] as f32);
        if w <= 0.0 || h <= 0.0 {
            return full;
        }
        let k = (w / h) / (2.0 / 3.0);
        let keep = if k > 1.0 { Vec2::new(1.0 / k, 1.0) } else { Vec2::new(1.0, k) };
        Rect::from_center_size(full.center(), keep)
    }

    /// The picture box of a card: the middle of the texture, or a grey box while it loads.
    pub fn picture(p: &egui::Painter, r: Rect, tex: Option<TextureId>) {
        let Some(t) = tex else {
            p.rect_filled(r, st::RADIUS, st::THUMB_BG);
            return;
        };
        let size = p.ctx().tex_manager().read().meta(t).map_or([2, 3], |m| m.resolution);
        p.add(egui::epaint::RectShape::filled(r, st::RADIUS, Color32::WHITE).with_texture(t, crop(size)));
    }

    /// The badge at the upper left of picture `thumb`.
    pub fn badge(p: &egui::Painter, thumb: Rect, text: &str) {
        let g = p.layout_no_wrap(text.to_string(), FontId::proportional(st::FONT_BADGE), Color32::WHITE);
        let size = g.size() + Vec2::new(2.0 * st::BADGE_PAD_X, 2.0 * st::BADGE_PAD_Y);
        let r = Rect::from_min_size(thumb.min + Vec2::splat(st::BADGE_EDGE), size);
        p.rect_filled(r, st::BADGE_RADIUS, st::BADGE_BG);
        p.galley(r.min + Vec2::new(st::BADGE_PAD_X, st::BADGE_PAD_Y), g, Color32::WHITE);
    }
}

/// The height of a search row (the picture is 16:9).
pub fn search_row_h() -> f32 {
    (st::SEARCH_THUMB_W * 9.0 / 16.0).round() + st::SEARCH_ROW_GAP
}

/// `3:07`, `1:02:03`.
pub fn length_text(secs: u64) -> String {
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

/// The views and the age of a card, as the answer wrote them, joined by ` · `. None: the answer
/// has neither (REQ-YT-062).
pub fn stats_text(c: &YtCard) -> Option<String> {
    let parts: Vec<&str> = [c.views.as_deref(), c.published.as_deref()].into_iter().flatten().collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// The window state of the YouTube pages.
pub struct Yt {
    source: Arc<dyn YtSource>,
    wake: Arc<dyn Fn() + Send + Sync>,
    tx: Sender<Reply>,
    rx: Receiver<Reply>,
    pub cur: Sec,
    secs: HashMap<Sec, SecState>,
    /// The pages that `Esc` goes back to (a playlist: its list; the search: where it came from).
    back: Vec<Sec>,
    pub zone: Zone,
    rev: u64,
    /// The search field has the keyboard.
    pub editing: bool,
    pub query: String,
    /// The size of the area of the last draw.
    view: Vec2,
    pub logs: Vec<String>,
    /// The video of the last card that was opened.
    pub opened: Option<String>,
    /// The watch page of an opened video (Y-UI-WATCH). It covers the main area.
    pub watch: Option<Watch>,
    /// The open channel pages, the last one on top. `cur` is `Sec::Channel` of one of them, or a page
    /// that was opened from it (a playlist, the search: `back`).
    layers: Vec<Layer>,
    /// The video that plays in the play overlay (`take_play` to `play_over`).
    playing: Option<String>,
    /// Where the videos of this run stopped (REQ-YT-163).
    positions: Positions,
    /// How the members-only videos are shown (REQ-YT-191).
    members_only: MembersOnly,
    /// A members-only card was picked: the window has to say so (`take_blocked`).
    blocked: bool,
    /// Its watch page while it is not shown (a card was played, or the user left the page): it says
    /// which video is next. It asks for no comments.
    kept: Option<Watch>,
    /// The pictures of the cards of the last draw, by index: where the play overlay grows from.
    thumbs: Vec<(usize, Rect)>,
    /// The same of the Shorts cards, by shelf and place in it.
    short_thumbs: Vec<((usize, usize), Rect)>,
    /// The page arrows of the Shorts shelves of the last draw: by shelf and `true` for the next one.
    shelf_arrows: Vec<((usize, bool), Rect)>,
    /// The picture of the card that was played last (`take_from`).
    from: Option<Rect>,
    /// The log line of the last draw (`NFVIEW_UI_LAYOUT`).
    pub layout_line: Option<String>,
    /// The top bar has the keyboard focus (the model's `Focus::Nav`): no ring in the pages.
    pub bar_focus: bool,
    /// A key moved the focus (no ring before it, as the home page, REQ-STY-010); a click clears it.
    pub keyed: bool,
    threads: bool,
    /// The cookie file of `omniplay login youtube`. A page that failed with not-logged-in starts
    /// a check of its modification time every 2 s (REQ-YT-094, REQ-MSV-040).
    login_file: Option<PathBuf>,
    login_watch: Option<crate::browse_relogin::Watch>,
    /// The refresh ran once (the first `loggedOut`): the program tries it only once.
    refresh_started: bool,
    /// The refresh failed: the notice with the 重新登入 button is shown (REQ-YT-094).
    pub login_notice: bool,
    /// REQ-YT-100: the page (`home` or `search`) of the load whose `first-card` line is not yet written.
    first_card_page: Option<&'static str>,
    rtx: Sender<bool>,
    rrx: Receiver<bool>,
}

impl Yt {
    pub fn new(source: Arc<dyn YtSource>, wake: Arc<dyn Fn() + Send + Sync>) -> Yt {
        let (tx, rx) = std::sync::mpsc::channel();
        let login_file = source.login_file();
        let (rtx, rrx) = std::sync::mpsc::channel();
        let _ = yc::t_s();
        source.start_prewarm();
        let members_only = source.members_only();
        Yt { source, wake, tx, rx, cur: Sec::Home, secs: HashMap::new(), back: Vec::new(), zone: Zone::Nav(0), rev: 0, editing: false, query: String::new(), view: Vec2::new(1000.0, 600.0), logs: Vec::new(), opened: None, watch: None, layers: Vec::new(), playing: None, positions: Positions::default(), members_only, blocked: false, kept: None, thumbs: Vec::new(), short_thumbs: Vec::new(), shelf_arrows: Vec::new(), from: None, layout_line: None, bar_focus: false, keyed: false, threads: true, login_file, login_watch: None, refresh_started: false, login_notice: false, first_card_page: None, rtx, rrx }
    }


    /// Tests: requests run on the calling thread (`poll` then has the reply at once).
    #[cfg(test)]
    pub fn sync(mut self) -> Yt {
        self.threads = false;
        self
    }

    fn log(&mut self, msg: String) {
        self.logs.push(msg);
    }

    /// The choice changed (REQ-YT-191): the loaded pages show their cards again, with no request.
    pub fn set_members_only(&mut self, mode: MembersOnly) {
        self.members_only = mode;
        self.secs.values_mut().chain(self.layers.iter_mut().flat_map(|l| l.parked.values_mut())).for_each(|s| s.show_members(mode));
        self.watch.iter_mut().chain(&mut self.kept).chain(self.layers.iter_mut().filter_map(|l| l.watch.as_mut())).for_each(|w| w.set_members_only(mode));
    }

    pub fn members_only(&self) -> MembersOnly {
        self.members_only
    }

    /// The members-only video `id` was picked: it is not opened and nothing is asked for
    /// (REQ-YT-193 (b)).
    fn block(&mut self, id: &str) {
        self.log(format!("[youtube] members-only blocked id={id}"));
        self.blocked = true;
    }

    /// A members-only card was picked, once: the window shows `youtube_play::MEMBERS_ONLY_MSG`.
    pub fn take_blocked(&mut self) -> bool {
        std::mem::take(&mut self.blocked)
    }

    /// The tab was opened: the page shown last stays; the first time it is 首頁.
    pub fn enter(&mut self) {
        self.log("youtube open".into());
        self.show(self.cur.clone());
    }

    /// The nav index of the page shown (the playlist and its list share 播放清單).
    pub fn nav_index(&self) -> Option<usize> {
        match self.cur {
            Sec::Home => Some(0),
            Sec::Subs => Some(1),
            // Not a playlist of a channel page.
            Sec::Playlist(_) if self.list_of_channel() => None,
            Sec::Playlists | Sec::Playlist(_) => Some(2),
            Sec::Search | Sec::Channel(_) => None,
        }
    }

    pub fn load_of(&self, sec: &Sec) -> Option<Load> {
        self.secs.get(sec).map(|s| s.load)
    }

    pub fn cards_of(&self, sec: &Sec) -> &[YtCard] {
        self.secs.get(sec).map_or(&[], |s| &s.cards)
    }

    pub fn lists_of(&self, sec: &Sec) -> &[YtPlaylist] {
        self.secs.get(sec).map_or(&[], |s| &s.lists)
    }

    pub fn focus_of(&self, sec: &Sec) -> usize {
        self.secs.get(sec).map_or(0, |s| s.focus)
    }

    /// The page shown. A page not asked for yet, or one that failed, is asked for.
    pub fn show(&mut self, sec: Sec) {
        let ask = self.secs.get(&sec).is_none_or(|s| matches!(s.load, Load::Failed(_)));
        self.halt();
        self.cur = sec.clone();
        self.log(format!("youtube page={}", sec.name()));
        if ask {
            self.reload(sec);
        }
        self.zone = match self.nav_index() {
            Some(i) if matches!(self.zone, Zone::Nav(_)) => Zone::Nav(i),
            _ => self.zone,
        };
    }

    /// A pick in the left list: the page, and the way back is the list itself.
    pub fn pick_nav(&mut self, i: usize) {
        let Some((sec, _)) = NAV.get(i) else { return };
        self.back.clear();
        self.drop_layers();
        self.editing = false;
        self.zone = Zone::Nav(i);
        self.show(sec.clone());
    }

    fn next_rev(&mut self) -> u64 {
        self.rev += 1;
        self.rev
    }

    /// REQ-YT-100: the first draw of a home or search load that has a card writes `first-card`.
    fn note_first_card(&mut self) {
        let Some(page) = self.first_card_page else { return };
        if self.cur.name() == page && !self.cards_of(&self.cur).is_empty() {
            self.first_card_page = None;
            self.log(yc::load_line(page, "first-card"));
        }
    }

    /// Ask for a page, or for its next page (only when the page has the token). The reply is
    /// `poll`ed.
    fn request(&mut self, sec: Sec, more: bool) {
        let rev = self.next_rev();
        let (rev, ask) = if more {
            let Some(s) = self.secs.get_mut(&sec) else { return };
            let Some(token) = s.next.clone() else { return };
            s.more = true;
            s.more_failed = false;
            (s.rev, Ask::More(token))
        } else {
            self.secs.insert(sec.clone(), SecState::new(rev));
            (rev, Ask::First)
        };
        self.send(sec, rev, ask);
    }

    /// Ask for a page again with its chip (F5, the way back to a failed page): the cards of the
    /// selected chip, or the home when that chip has no token. The bar and the selection stay.
    fn reload(&mut self, sec: Sec) {
        let rev = self.next_rev();
        let Some(s) = self.secs.get_mut(&sec).filter(|s| !s.chips.is_empty()) else { return self.request(sec, false) };
        let ask = s.chips.get(s.chip).and_then(|c| c.token.clone()).map_or(Ask::First, Ask::Chip);
        s.restart(rev);
        self.send(sec, rev, ask);
    }

    /// Chip `i` of the home was picked (REQ-YT-130, 131). The selected one sends nothing.
    pub fn pick_chip(&mut self, i: usize) {
        let Some(s) = self.secs.get_mut(&Sec::Home).filter(|s| i < s.chips.len() && i != s.chip) else { return };
        (s.chip, s.chip_focus) = (i, i);
        self.log(format!("youtube chip select index={i}"));
        self.reload(Sec::Home);
    }

    /// The chips of the home and the selected one.
    pub fn chips(&self) -> (&[yc::Chip], usize) {
        self.secs.get(&Sec::Home).map_or((&[], 0), |s| (&s.chips, s.chip))
    }

    /// The shown page has chips.
    fn has_chips(&self) -> bool {
        self.secs.get(&self.cur).is_some_and(|s| !s.chips.is_empty())
    }

    /// The keyboard goes to chip `i`, or the last one.
    fn focus_chip(&mut self, i: usize) {
        if let Some(s) = self.secs.get_mut(&self.cur) {
            s.chip_focus = i.min(s.chips.len().saturating_sub(1));
            s.chip_reveal = true;
            self.zone = Zone::Chips;
        }
    }

    /// The width of the left list of the page shown.
    fn nav_w(&self) -> f32 {
        if self.cur == Sec::Home { home::NAV_W } else { st::NAV_W }
    }

    /// Send the request `ask` of the page `sec`, whose state has `rev`.
    fn send(&mut self, sec: Sec, rev: u64, ask: Ask) {
        let kind = if let Ask::Chip(_) = ask { " chip=true" } else { "" };
        self.log(format!("youtube request page={} more={}{kind}", sec.name(), matches!(ask, Ask::More(_))));
        if ask == Ask::First {
            self.first_card_page = match sec {
                Sec::Home => Some("home"),
                Sec::Search => Some("search"),
                _ => None,
            };
        }
        let (source, tx, wake) = (self.source.clone(), self.tx.clone(), self.wake.clone());
        let term = self.query.trim().to_string();
        let of = self.layers.iter().find(|l| Sec::Channel(l.id) == sec).map(|l| &l.channel);
        let (tab, channel) = (of.and_then(Channel::shown_tab).cloned(), of.map(|c| c.id.clone()).unwrap_or_default());
        let (lists, public) = (tab.as_ref().is_some_and(|t| t.kind == yc::ChannelTabKind::Playlists), self.list_of_channel());
        let sec2 = sec.clone();
        let work = move || {
            let res = match (&sec2, &ask) {
                (_, Ask::More(n)) if lists => source.more_playlists(n).map(Data::Lists),
                (_, Ask::More(n)) => source.more(n).map(Data::Page),
                (_, Ask::Chip(t)) => source.chip(t).map(Data::Page),
                (Sec::Home, _) => source.home().map(Data::Page),
                (Sec::Subs, _) => source.subscriptions().map(Data::Page),
                (Sec::Playlists, _) => source.playlists().map(|lists| Data::Lists(ListPage { lists, next: None })),
                (Sec::Playlist(id), _) if public => source.channel_playlist(id).map(Data::Page),
                (Sec::Playlist(id), _) => source.playlist(id).map(Data::Page),
                (Sec::Search, _) => source.search(&term).map(Data::Page),
                (Sec::Channel(_), _) => match tab {
                    None => source.channel(&channel).map(Data::Channel),
                    Some(t) if t.kind == yc::ChannelTabKind::Videos => source.channel_videos(&t).map(Data::Page),
                    Some(t) => source.channel_playlists(&t).map(Data::Lists),
                },
            };
            let _ = tx.send(Reply { sec: sec2, rev, ask, res });
            wake();
        };
        if self.threads {
            std::thread::spawn(work);
        } else {
            work();
        }
    }

    /// Take the replies that came. True: something changed.
    pub fn poll(&mut self) -> bool {
        let mut changed = self.watch.as_mut().is_some_and(|w| w.poll());
        // An answer that was on its way when the user left the page: the playlist panel.
        for w in self.kept.iter_mut().chain(self.layers.iter_mut().filter_map(|l| l.watch.as_mut())) {
            w.poll();
        }
        self.pump_watch();
        let mut logged_out = false;
        let mut nudge = false;
        while let Ok(r) = self.rx.try_recv() {
            let Some(s) = self.secs.get_mut(&r.sec).filter(|s| s.rev == r.rev) else {
                self.log(format!("youtube reply dropped page={}", r.sec.name()));
                continue;
            };
            changed = true;
            let more = matches!(r.ask, Ask::More(_));
            let mut ask_tab = false;
            let line: String;
            match r.res {
                Ok(Data::Page(p)) if more => {
                    s.load = Load::Ready;
                    s.more = false;
                    let shown = shown_cards(&p.cards, self.members_only);
                    let stop = s.take_next(shown.is_empty() && p.shorts.is_empty(), p.next.clone()).map(|why| format!(" stop={why}")).unwrap_or_default();
                    line = format!("youtube reply page={} more=true cards={} next={}{stop}", r.sec.name(), p.cards.len(), s.next.is_some());
                    let start = s.all.len();
                    s.cards.extend(shown);
                    s.all.extend(p.cards);
                    s.shelves.extend(p.shorts.into_iter().map(|x| ShelfState::new(x, start, &s.all, self.members_only)));
                }
                Ok(Data::Page(p)) => {
                    s.load = Load::Ready;
                    s.next = p.next;
                    s.history_off = p.history_off;
                    s.nudge = p.nudge;
                    nudge |= p.nudge && r.sec == Sec::Home;
                    logged_out |= p.logged_out;
                    line = format!("youtube reply page={} cards={} next={}", r.sec.name(), p.cards.len(), s.next.is_some());
                    s.cards = shown_cards(&p.cards, self.members_only);
                    s.all = p.cards;
                    s.shelves = p.shorts.into_iter().map(|x| ShelfState::new(x, 0, &s.all, self.members_only)).collect();
                    s.shelf_focus = None;
                    // The answer to a chip has no bar: the one of the home stays.
                    if r.ask == Ask::First {
                        s.chip = p.chips.iter().position(|c| c.selected).unwrap_or(0);
                        s.chip_focus = s.chip;
                        s.chips = p.chips;
                    }
                }
                Ok(Data::Lists(l)) if more => {
                    s.load = Load::Ready;
                    s.more = false;
                    let stop = s.take_next(l.lists.is_empty(), l.next).map(|why| format!(" stop={why}")).unwrap_or_default();
                    line = format!("youtube reply page={} more=true playlists={} next={}{stop}", r.sec.name(), l.lists.len(), s.next.is_some());
                    s.lists.extend(l.lists);
                }
                Ok(Data::Lists(l)) => {
                    s.load = Load::Ready;
                    line = format!("youtube reply page={} playlists={}", r.sec.name(), l.lists.len());
                    s.next = l.next;
                    s.lists = l.lists;
                }
                Ok(Data::Channel(info)) => {
                    line = format!("youtube reply page=channel tabs={}", info.tabs.len());
                    // No tab: no second request (REQ-YT-170 (c)).
                    ask_tab = !info.tabs.is_empty();
                    if !ask_tab {
                        s.load = Load::Ready;
                    }
                    if let Some(l) = self.layers.iter_mut().find(|l| Sec::Channel(l.id) == r.sec) {
                        l.channel.set_info(info);
                    }
                }
                // Not while `autoload` looks for the first item: that page failed as a whole.
                Err(e) if more && s.load == Load::Ready => {
                    s.more = false;
                    s.more_failed = true;
                    line = format!("youtube reply page={} more=true failed={}", r.sec.name(), Fail::of(&e).name());
                }
                Err(e) => {
                    let f = Fail::of(&e);
                    s.more = false;
                    s.load = Load::Failed(f);
                    line = match e {
                        Error::Http(code) => format!("youtube reply page={} failed={} status={code}", r.sec.name(), f.name()),
                        _ => format!("youtube reply page={} failed={}", r.sec.name(), f.name()),
                    };
                }
            }
            self.log(line);
            if ask_tab {
                self.send(r.sec, r.rev, Ask::First);
            } else {
                self.autoload(r.sec);
            }
        }
        if logged_out && !self.refresh_started {
            if self.source.has_cookie() {
                self.start_refresh();
            } else {
                self.refresh_started = true;
                self.log("youtube logged_out=1 refresh skip=no-cookie".into());
            }
        }
        // The home has nothing of its own: the focus goes to the search field, once for a reply
        // (`Esc` comes back to the home with the text and the trending cards).
        if nudge && self.cur == Sec::Home && !self.editing && self.watch.is_none() {
            self.open_search();
        }
        while let Ok(ok) = self.rrx.try_recv() {
            changed = true;
            if ok {
                self.log("relogin refresh ok service=youtube".into());
                self.request(self.cur.clone(), false);
            } else {
                self.log("relogin refresh failed service=youtube".into());
                self.login_notice = true;
                self.ask_again_anon();
            }
        }
        changed |= self.check_login();
        changed
    }

    /// The first `loggedOut`: refresh the login once on a worker thread (REQ-YT-094).
    fn start_refresh(&mut self) {
        self.refresh_started = true;
        self.log("youtube logged_out=1 refresh start".into());
        let (source, tx, wake) = (self.source.clone(), self.rtx.clone(), self.wake.clone());
        let work = move || {
            let _ = tx.send(source.refresh_login().is_ok());
            wake();
        };
        if self.threads {
            std::thread::spawn(work);
        } else {
            work();
        }
    }

    /// The refresh failed, the source is anonymous now (REQ-YT-250 (g)): ask for the page shown
    /// again. A search field without a search has nothing to ask for: the home is asked. So is a
    /// home with the nudge text, which put that field over itself.
    fn ask_again_anon(&mut self) {
        let asked = self.secs.contains_key(&self.cur);
        if asked {
            self.request(self.cur.clone(), false);
        }
        if self.cur != Sec::Home && (!asked || self.secs.get(&Sec::Home).is_some_and(|s| s.nudge)) {
            self.request(Sec::Home, false);
        }
    }

    /// The 重新登入 button: the browser login, and the cookie file is checked for a change.
    pub fn relogin_clicked(&mut self) {
        self.log("relogin start service=youtube".into());
        self.source.start_login();
    }

    /// Not-logged-in pages: check the cookie file; when it changed, ask these pages again.
    /// The check stops when no page is in that state. Log lines: service and signal only.
    fn check_login(&mut self) -> bool {
        let expired: Vec<Sec> = self.secs.iter().filter(|(_, s)| s.load == Load::Failed(Fail::NotLoggedIn)).map(|(k, _)| k.clone()).collect();
        let Some(file) = self.login_file.clone() else { return false };
        if expired.is_empty() && !self.login_notice {
            if self.login_watch.take().is_some() {
                self.log("relogin watch stopped service=youtube".into());
            }
            return false;
        }
        if self.login_watch.is_none() {
            let wake = self.wake.clone();
            self.login_watch = Some(crate::browse_relogin::Watch::start(crate::service::ServiceId::YouTube, file, crate::browse_relogin::CHECK_EVERY, wake));
            self.log(format!("relogin watch service=youtube every_s={}", crate::browse_relogin::CHECK_EVERY.as_secs()));
            return false;
        }
        if !self.login_watch.as_ref().is_some_and(|w| w.take_changed()) {
            return false;
        }
        self.log("relogin reload service=youtube".into());
        self.login_notice = false;
        let mut secs = expired;
        if !secs.contains(&self.cur) {
            secs.push(self.cur.clone());
        }
        for sec in secs {
            self.request(sec, false);
        }
        true
    }

    // ---- the watch page (Y-UI-WATCH) ----

    /// Open the watch page of `card`. The log lines of the page go to `logs`.
    fn open_watch(&mut self, card: YtCard, list: Option<String>) {
        let mut w = Watch::open_in(self.source.clone(), self.wake.clone(), self.threads, card, list, None, self.positions.clone());
        // The choice in use now: the source can have the one of the start.
        w.set_members_only(self.members_only);
        w.bar_focus = self.bar_focus;
        w.keyed = self.keyed;
        self.halt();
        self.keep_playing();
        self.watch = Some(w);
        self.pump_watch();
    }

    /// The watch page goes: the one of the video that plays is kept (`kept`).
    fn keep_playing(&mut self) {
        if self.kept.is_none()
            && let Some(mut w) = self.watch.take_if(|w| self.playing.as_ref() == Some(&w.card.video_id))
        {
            w.halt();
            self.kept = Some(w);
        }
    }

    /// The watch page of the video that plays; nothing plays: the one shown.
    fn playing_watch(&self) -> Option<&Watch> {
        let shown = self.watch.as_ref().filter(|w| self.playing.as_ref().is_none_or(|p| *p == w.card.video_id));
        self.kept.as_ref().or(shown).or_else(|| self.layers.get(self.playing_layer()?)?.watch.as_ref())
    }

    /// The channel page that covers the watch page of the video that plays.
    fn playing_layer(&self) -> Option<usize> {
        let id = self.playing.as_ref()?;
        self.layers.iter().rposition(|l| l.watch.as_ref().is_some_and(|w| w.card.video_id == *id))
    }

    // ---- the channel page (Y-CHANNEL) ----

    /// The channel page that `cur` is, or that the page shown was opened from.
    pub fn channel(&self) -> Option<&Channel> {
        self.layers.last().map(|l| &l.channel)
    }

    /// The page shown is a channel page.
    pub fn shows_channel(&self) -> bool {
        self.watch.is_none() && matches!(self.cur, Sec::Channel(_))
    }

    /// The playlist shown is one of a channel page: `Esc` goes back to it.
    fn list_of_channel(&self) -> bool {
        matches!(self.back.last(), Some(Sec::Channel(_)))
    }

    /// Open the page of the channel `id` over the page shown (REQ-YT-170). `name`: shown until the
    /// answer comes. The page of this channel is shown already: nothing.
    pub fn open_channel(&mut self, id: String, name: String, via: &str) {
        if self.shows_channel() && self.channel().is_some_and(|c| c.id == id) {
            return;
        }
        self.halt();
        self.editing = false;
        self.log(format!("youtube channel open via={via}"));
        let n = self.next_rev();
        self.layers.push(Layer { id: n, channel: Channel::new(id, name), parked: HashMap::new(), from: self.cur.clone(), zone: self.zone, watch: self.watch.take() });
        self.cur = Sec::Channel(n);
        self.zone = Zone::Grid;
        self.request(self.cur.clone(), false);
    }

    /// Back to the page under the channel page, as it was (REQ-YT-174).
    fn close_channel(&mut self) {
        self.halt();
        let Some(l) = self.layers.pop() else { return };
        self.secs.remove(&Sec::Channel(l.id));
        (self.cur, self.zone, self.watch) = (l.from, l.zone, l.watch);
        self.log(format!("youtube channel close page={}", if self.watch.is_some() { "watch" } else { self.cur.name() }));
    }

    /// Every channel page goes. The watch page of the video that plays is kept.
    fn drop_layers(&mut self) {
        for mut l in std::mem::take(&mut self.layers) {
            self.secs.remove(&Sec::Channel(l.id));
            if self.kept.is_none() {
                self.kept = l.watch.take_if(|w| self.playing.as_ref() == Some(&w.card.video_id));
            }
        }
    }

    /// A tab of a channel page, or a page whose cards are all hidden (REQ-YT-192), without an item
    /// that is shown, but with a next page: ask for it, and the page stays `Loading` until an item
    /// comes (REQ-YT-172). `take_next` ends it after
    /// `MAX_EMPTY_PAGES` next pages.
    fn autoload(&mut self, sec: Sec) {
        let tab = self.layers.iter().find(|l| Sec::Channel(l.id) == sec).and_then(|l| l.channel.shown_tab()).map(|t| t.kind.path());
        let Some(s) = self.secs.get_mut(&sec).filter(|s| s.load == Load::Ready && s.is_empty() && s.next.is_some() && (tab.is_some() || !s.all.is_empty())) else { return };
        s.load = Load::Loading;
        // The first page is page 1.
        let page = s.empty_pages + 2;
        self.log(match tab {
            Some(tab) => format!("youtube channel tab={tab} autoload page={page}"),
            None => format!("youtube page={} autoload page={page}", sec.name()),
        });
        self.request(sec, true);
    }

    /// Tab `i` of the channel page (REQ-YT-172). One that was loaded is as it was left.
    fn pick_tab(&mut self, i: usize) {
        let cur = self.cur.clone();
        let rev = self.next_rev();
        let Some(l) = self.layers.last_mut().filter(|l| l.channel.tab != i && i < l.channel.tabs().len()) else { return };
        if let Some(mut s) = self.secs.remove(&cur).filter(|s| s.load == Load::Ready) {
            // The answer to a request on its way is dropped (new `rev`): it is asked for again.
            s.rev = rev;
            s.more = false;
            s.scroll.halt();
            l.parked.insert(l.channel.tab, s);
        }
        l.channel.tab = i;
        let old = l.parked.remove(&i);
        self.log(format!("youtube channel tab={i}"));
        match old {
            Some(s) => drop(self.secs.insert(cur, s)),
            None => self.request(cur, false),
        }
    }

    /// What a press or `Enter` on an item of the channel header does.
    fn head_pick(&mut self, h: Head) {
        match h {
            Head::Back => self.close_channel(),
            Head::Tab(i) => {
                self.zone = Zone::Head(h);
                self.pick_tab(i);
            }
        }
    }

    /// A key on the header of the channel page.
    fn head_key(&mut self, h: Head, k: Key) -> KeyOut {
        let Some(c) = self.channel() else { return KeyOut::None };
        let (tabs, tab) = (c.tabs().len(), c.tab);
        match (k, h) {
            (Key::Up, Head::Back) => return KeyOut::Bar,
            (Key::Up, Head::Tab(_)) => self.zone = Zone::Head(Head::Back),
            (Key::Left, Head::Tab(i)) if i > 0 => self.zone = Zone::Head(Head::Tab(i - 1)),
            (Key::Left, _) => self.zone = Zone::Nav(0),
            (Key::Right, Head::Tab(i)) if i + 1 < tabs => self.zone = Zone::Head(Head::Tab(i + 1)),
            (Key::Down, Head::Back) if tabs > 0 => self.zone = Zone::Head(Head::Tab(tab)),
            (Key::Down, Head::Tab(_)) => {
                let cols = self.cols();
                if let Some(s) = self.secs.get_mut(&self.cur).filter(|s| s.load == Load::Ready && !s.is_empty()) {
                    if s.focus >= cols {
                        s.focus = 0;
                    }
                    s.reveal = true;
                    self.zone = Zone::Grid;
                }
            }
            (Key::Enter, _) => self.head_pick(h),
            _ => {}
        }
        KeyOut::None
    }

    /// The channel of the video that plays: its id and name. None: the id is not known (yet).
    pub fn playing_channel(&self) -> Option<(String, String)> {
        self.playing_watch()?.channel()
    }

    /// The channel name of the play overlay was pressed (REQ-YT-170 (a)). The play goes on.
    pub fn open_playing_channel(&mut self) {
        if let Some((id, name)) = self.playing_channel() {
            self.keyed = false;
            self.open_channel(id, name, "overlay");
        }
    }

    /// The chapters of the video `id` that plays (REQ-YT-067). Empty: none, or not known yet.
    pub fn playing_chapters(&self, id: &str) -> &[crate::youtube_catalog::Chapter] {
        self.playing_watch().filter(|w| w.card.video_id == id).and_then(|w| w.data.as_ref()).map_or(&[], |d| &d.chapters)
    }

    /// The card of the video that plays, for the play overlay.
    pub fn playing_card(&self) -> Option<&YtCard> {
        self.playing_watch().map(|w| &w.card)
    }

    /// How far the video that plays was watched before it started and its length, in seconds, and
    /// the share of the bar (REQ-YT-162). None: its length is not known.
    pub fn playing_watched(&self) -> Option<(f64, f64, f32)> {
        let c = self.playing_card()?;
        let known = Some(c.length_secs as f64).filter(|l| *l > 0.0);
        let Some((pos, length)) = self.positions.watched(&c.video_id, c.served()) else { return known.map(|l| (0.0, l, 0.0)) };
        let length = Some(length).filter(|l| *l > 0.0)?;
        let share = self.positions.progress(&c.video_id, c.served()).unwrap_or((pos / length) as f32);
        Some((pos.min(length), length, share))
    }

    /// `Watch::start_again` of the video that plays.
    pub fn start_again(&self) -> Option<u32> {
        self.playing_watch()?.start_again()
    }

    /// The page shown is the watch page of the video that plays.
    pub fn shows_playing(&self) -> bool {
        self.watch.as_ref().is_some_and(|w| self.playing.as_ref() == Some(&w.card.video_id))
    }

    /// 展開 of the play overlay: the watch page of the video that plays is shown (REQ-YT-152 (c)).
    pub fn expand(&mut self) {
        let under = self.playing_layer();
        let Some(mut w) = self.kept.take().or_else(|| self.layers.get_mut(under?)?.watch.take()) else { return };
        self.halt();
        self.editing = false;
        w.bar_focus = self.bar_focus;
        w.keyed = false;
        self.opened = Some(w.card.video_id.clone());
        self.log("youtube watch open via=expand".into());
        self.watch = Some(w);
    }

    /// A play waits for `take_play`.
    pub fn wants_play(&self) -> bool {
        self.watch.iter().chain(&self.kept).any(|w| w.wants_play())
    }

    /// Where the play of `take_play` was asked for (REQ-YT-150 (a)), once: the picture of the card,
    /// or the player box of the watch page as far as it is in view.
    pub fn take_from(&mut self, ctx: &egui::Context) -> Option<Rect> {
        self.from.take().or_else(|| {
            self.watch.as_ref()?;
            // The id of `browse_youtube_watch::Col::press`.
            ctx.read_response(egui::Id::unique(("yt-watch", watch::Item::Player, 0usize))).map(|r| r.rect)
        })
    }

    /// The play is over and no other one follows (the play overlay closed).
    pub fn play_over(&mut self) {
        self.playing = None;
        self.kept = None;
    }

    /// Leave the watch page: what it loaded, the comments too, is dropped.
    fn close_watch(&mut self) {
        let shown = self.watch.is_some();
        self.keep_playing();
        self.watch = None;
        if shown {
            self.log("youtube watch close".into());
        }
    }

    /// The tab was left (another item of the top bar).
    pub fn leave(&mut self) {
        self.halt();
        self.close_watch();
    }

    /// Move the log lines of the watch page into `logs`.
    fn pump_watch(&mut self) {
        for w in self.watch.iter_mut().chain(&mut self.kept).chain(self.layers.iter_mut().filter_map(|l| l.watch.as_mut())) {
            let l = std::mem::take(&mut w.logs);
            self.logs.extend(l);
        }
    }

    fn apply_watch(&mut self, out: watch::Out) -> KeyOut {
        self.pump_watch();
        match out {
            watch::Out::None => KeyOut::None,
            watch::Out::Bar => KeyOut::Bar,
            watch::Out::Close => {
                self.close_watch();
                KeyOut::None
            }
            watch::Out::Open(c) if c.members_only => {
                self.block(&c.video_id);
                KeyOut::None
            }
            watch::Out::Open(c) => {
                self.open_watch(c, None);
                KeyOut::None
            }
            watch::Out::Channel(id, name) => {
                self.open_channel(id, name, "watch");
                KeyOut::None
            }
        }
    }

    /// The video and the second that the player has to start at, once (a play button or a
    /// chapter of the watch page).
    pub fn take_play(&mut self) -> Option<(String, u32)> {
        let play = match self.watch.as_mut().and_then(|w| w.take_play()) {
            Some(p) => {
                self.kept = None;
                self.halt();
                Some(p)
            }
            None => self.kept.as_mut().and_then(|w| w.take_play()),
        };
        if let Some((id, _)) = &play {
            self.playing = Some(id.clone());
        }
        play
    }

    /// Another page or the player comes: the running scroll animation, fling or drag of the
    /// pages ends where it is; the position stays for the way back (REQ-YT-112 (e)).
    fn halt(&mut self) {
        for s in self.secs.values_mut() {
            s.scroll.halt();
        }
        if let Some(w) = self.watch.as_mut() {
            w.halt();
        }
    }

    /// A play ended by itself (REQ-YT-092): the watch page of the next video of the playlist
    /// replaces this one and asks to play it at once, without a count down. False: not a
    /// playlist, the last video, or no watch page: the page stays as it is. The user left the
    /// page: the page shown stays (`replace_watch`).
    pub fn autoplay_next(&mut self) -> bool {
        let next = self.playing_watch().and_then(|w| w.next_in_playlist());
        self.replace_watch(next)
    }

    /// `autoplay_next` would go on.
    pub fn can_autoplay(&self) -> bool {
        self.playing_watch().is_some_and(|w| w.has_next_in_playlist())
    }

    /// `Shift`+`N` (`next`) or `Shift`+`P` has a video to play (`Watch::can_step`).
    pub fn can_step(&self, next: bool) -> bool {
        self.playing_watch().is_some_and(|w| w.can_step(next))
    }

    /// The watch page of that video replaces this one and asks to play it (REQ-PLAY-075).
    pub fn step_video(&mut self, next: bool) -> bool {
        let to = self.playing_watch().and_then(|w| w.step(next));
        self.replace_watch(to)
    }

    fn replace_watch(&mut self, to: Option<Watch>) -> bool {
        let Some(mut w) = to else { return false };
        w.set_members_only(self.members_only);
        // The user left the page of the video before, or a channel page covers it.
        if self.kept.is_some() || (!self.shows_playing() && self.playing_layer().is_some()) {
            self.kept = Some(w);
            self.pump_watch();
            return true;
        }
        w.bar_focus = self.bar_focus;
        w.keyed = self.keyed;
        self.opened = Some(w.card.video_id.clone());
        self.watch = Some(w);
        self.pump_watch();
        true
    }

    /// Video `id` stopped at `pos` seconds: kept for this run (REQ-YT-163). `length`: None when the
    /// player did not tell it (an ad was on); then the one of this run or of a card.
    pub fn record_stop(&self, id: &str, pos: f64, length: Option<f64>) {
        let card = || {
            let cards = self.secs.values().flat_map(|s| &s.cards).chain(self.watch.iter().chain(&self.kept).chain(self.layers.iter().filter_map(|l| l.watch.as_ref())).map(|w| &w.card));
            cards.filter(|c| c.video_id == id).map(|c| c.length_secs).find(|l| *l > 0).map(|l| l as f64)
        };
        if let Some(length) = length.filter(|l| *l > 0.0).or_else(|| self.positions.length(id)).or_else(card) {
            self.positions.record(id, pos.max(0.0), length);
        }
    }

    /// `record_stop`, and the watch pages of the video are at that place (its chapters, and the
    /// play button).
    pub fn stopped(&mut self, id: &str, pos: f64, length: Option<f64>) {
        self.record_stop(id, pos, length);
        let under = self.layers.iter_mut().filter_map(|l| l.watch.as_mut());
        for w in self.watch.iter_mut().chain(&mut self.kept).chain(under).filter(|w| w.card.video_id == id) {
            w.pos = pos.max(0.0);
        }
    }

    /// Called once when a play ends: a home that is the nudge text is asked for once more, as the
    /// service recommends from the visitor's play (Y-ANON-OBS). The home that has cards is not
    /// asked again.
    pub fn reload_nudge(&mut self) {
        if self.secs.get(&Sec::Home).is_some_and(|s| s.nudge && s.load == Load::Ready) {
            self.log("youtube home reload after=play".into());
            self.request(Sec::Home, false);
        }
    }

    /// F5: ask the shown page again, or its next page when only that failed.
    pub fn retry(&mut self) {
        let sec = self.cur.clone();
        if sec == Sec::Search && !self.secs.contains_key(&sec) {
            return;
        }
        match self.secs.get(&sec) {
            Some(s) if s.more_failed => self.request(sec, true),
            _ => self.reload(sec),
        }
    }

    // ---- the search ----

    /// `/` or 搜尋 of the top bar: the search page with the field in use. The page before it
    /// is where `Esc` goes back.
    pub fn open_search(&mut self) {
        self.halt();
        self.close_watch();
        if self.cur != Sec::Search {
            self.back.push(self.cur.clone());
            self.cur = Sec::Search;
        }
        self.editing = true;
        self.zone = Zone::Grid;
        self.log("youtube page=search field".into());
    }

    /// `Enter` in the field: search YouTube only (REQ-YT-063). An empty term sends nothing.
    pub fn submit(&mut self) {
        let term = self.query.trim().to_string();
        if term.is_empty() {
            return;
        }
        self.log(format!("youtube search len={}", term.chars().count()));
        self.editing = false;
        self.zone = Zone::Grid;
        self.cur = Sec::Search;
        self.request(Sec::Search, false);
    }

    /// Leave the search page (`Esc`): the page it came from.
    fn close_search(&mut self) {
        self.halt();
        self.editing = false;
        let to = self.back.pop().unwrap_or(Sec::Home);
        self.zone = match NAV.iter().position(|(s, _)| *s == to) {
            Some(i) => Zone::Nav(i),
            None => Zone::Grid,
        };
        self.cur = to;
        self.log(format!("youtube page={}", self.cur.name()));
    }

    // ---- keys ----

    fn cols(&self) -> usize {
        match self.cur {
            Sec::Search => 1,
            Sec::Home => home::cards(self.view.x - self.nav_w()).cols,
            _ => metrics(self.view.x - st::NAV_W).cols,
        }
    }

    /// One key of the pages (not the keys of the top bar, which the window handles).
    pub fn key(&mut self, k: Key) -> KeyOut {
        self.keyed = true;
        if self.watch.is_some() && k != Key::Search {
            let out = self.watch.as_mut().map_or(watch::Out::None, |w| w.key(k));
            return self.apply_watch(out);
        }
        if k == Key::Retry {
            self.retry();
            return KeyOut::None;
        }
        if k == Key::Search {
            self.open_search();
            return KeyOut::None;
        }
        if self.editing {
            match k {
                Key::Enter => self.submit(),
                Key::Esc => self.close_search(),
                Key::Down => {
                    self.editing = false;
                    self.zone = Zone::Grid;
                }
                Key::Up => return KeyOut::Bar,
                _ => {}
            }
            return KeyOut::None;
        }
        if k == Key::Esc {
            match &self.cur {
                Sec::Search => self.close_search(),
                Sec::Playlist(_) => {
                    let to = self.back.pop().unwrap_or(Sec::Playlists);
                    self.show(to);
                    self.zone = Zone::Grid;
                }
                Sec::Channel(_) => self.close_channel(),
                _ => {}
            }
            return KeyOut::None;
        }
        if let Key::Page(p) = k {
            if let Some(s) = self.secs.get_mut(&self.cur).filter(|s| s.load == Load::Ready && !s.is_empty()) {
                s.page_keys.push(p);
                self.zone = Zone::Grid;
            }
            return KeyOut::None;
        }
        match self.zone {
            Zone::Nav(i) => match k {
                Key::Up if i == 0 => return KeyOut::Bar,
                Key::Up => self.zone = Zone::Nav(i - 1),
                Key::Down if i + 1 < NAV.len() => self.zone = Zone::Nav(i + 1),
                // The chips are under the list (REQ-YT-181 (e)).
                Key::Down if self.has_chips() => self.focus_chip(0),
                Key::Enter => self.pick_nav(i),
                // Only onto a page that has an item to stand on.
                Key::Right if self.secs.get(&self.cur).is_some_and(|s| s.load == Load::Ready && !s.is_empty()) => self.zone = Zone::Grid,
                _ => {}
            },
            Zone::Chips if self.has_chips() => return self.chip_key(k),
            Zone::Head(h) if matches!(self.cur, Sec::Channel(_)) => return self.head_key(h, k),
            Zone::Grid | Zone::Chips | Zone::Head(_) => {
                // The bar can go with a new answer.
                self.zone = Zone::Grid;
                return self.grid_key(k);
            }
        }
        KeyOut::None
    }

    /// A key on the chips under the left list (REQ-YT-181 (e)).
    fn chip_key(&mut self, k: Key) -> KeyOut {
        let Some(s) = self.secs.get_mut(&self.cur) else { return KeyOut::None };
        let at = s.chip_focus.min(s.chips.len() - 1);
        match k {
            Key::Up if at == 0 => self.zone = Zone::Nav(NAV.len() - 1),
            Key::Up => self.focus_chip(at - 1),
            Key::Down => self.focus_chip(at + 1),
            Key::Right if s.load == Load::Ready && !s.is_empty() => {
                s.focus = 0;
                s.shelf_focus = None;
                s.reveal = true;
                self.zone = Zone::Grid;
            }
            Key::Enter => self.pick_chip(at),
            _ => {}
        }
        KeyOut::None
    }

    fn grid_key(&mut self, k: Key) -> KeyOut {
        let cols = self.cols();
        let cur = self.cur.clone();
        let nav_i = self.nav_index().unwrap_or(0);
        let Some(s) = self.secs.get_mut(&cur) else {
            // No page to stand on: back to the list (or the bar from the search).
            match k {
                Key::Up => return KeyOut::Bar,
                Key::Left if cur != Sec::Search => self.zone = Zone::Nav(nav_i),
                _ => {}
            }
            return KeyOut::None;
        };
        if s.has_shelf() {
            return self.shelf_key(k);
        }
        let n = s.len();
        let at = s.focus.min(n.saturating_sub(1));
        match k {
            Key::Left if at % cols == 0 => {
                if !s.chips.is_empty() {
                    let chip = s.chip;
                    self.focus_chip(chip);
                } else if cur != Sec::Search {
                    self.zone = Zone::Nav(nav_i);
                }
                return KeyOut::None;
            }
            Key::Left => s.focus = at - 1,
            Key::Right if at + 1 < n && (at + 1) % cols != 0 => s.focus = at + 1,
            Key::Right => {}
            Key::Up if at >= cols => s.focus = at - cols,
            Key::Up if matches!(cur, Sec::Channel(_)) => {
                let tab = self.channel().filter(|c| !c.tabs().is_empty()).map(|c| Head::Tab(c.tab));
                self.zone = Zone::Head(tab.unwrap_or(Head::Back));
                return KeyOut::None;
            }
            Key::Up => return KeyOut::Bar,
            Key::Down if at + cols < n => s.focus = at + cols,
            Key::Down => {
                // A short last line: the last item.
                if at / cols < (n.saturating_sub(1)) / cols {
                    s.focus = n - 1;
                }
            }
            Key::Enter => {
                self.activate(at);
                return KeyOut::None;
            }
            _ => {}
        }
        s.reveal = true;
        KeyOut::None
    }

    /// `grid_key` of a home with a Shorts shelf: the shelf is one line (REQ-YT-202 (h)).
    fn shelf_key(&mut self, k: Key) -> KeyOut {
        let cols = self.cols();
        let main_w = self.view.x - self.nav_w();
        let nav_i = self.nav_index().unwrap_or(0);
        let Some(s) = self.secs.get_mut(&self.cur) else { return KeyOut::None };
        let n = s.cards.len();
        let lines = lines(n, cols, &s.shelves);
        let (line, col) = line_of(&lines, s.focus, s.shelf_focus);
        let Some(on) = lines.get(line).copied() else { return KeyOut::None };
        let len = |l: Line| match l {
            Line::Cards { len, .. } => len,
            Line::Shelf(k) => s.shelves[k].shown.len(),
        };
        // The middle of the picture of column `col`, from the left edge of the cards.
        let hm = home::cards(main_w);
        let sh = shorts::shelf(main_w - 2.0 * hm.pad);
        let middle = |l: Line, col: usize| match l {
            Line::Cards { .. } => col as f32 * (hm.card_w + hm.col_gap) + hm.thumb.x / 2.0,
            Line::Shelf(_) => col as f32 * (sh.card_w + shorts::GAP) + sh.card_w / 2.0,
        };
        let col = col.min(len(on) - 1);
        // `→` on the last card of a page, or `←` on the first one, turns the page (REQ-YT-202 (h)).
        let turn = match (k, on) {
            (Key::Right, Line::Shelf(i)) if col + 1 == len(on) && s.shelves[i].page + 1 < s.shelves[i].pages() => Some((i, s.shelves[i].page + 1, 0)),
            (Key::Left, Line::Shelf(i)) if col == 0 && s.shelves[i].page > 0 => Some((i, s.shelves[i].page - 1, yc::SHORTS_PAGE - 1)),
            _ => None,
        };
        if let Some((i, page, at)) = turn {
            s.shelves[i].turn(page);
            s.shelf_focus = Some((i, at.min(s.shelves[i].shown.len() - 1)));
            s.reveal = true;
            return KeyOut::None;
        }
        let to = match k {
            // The first card of a Shorts shelf does not move; a video row still goes to the chips
            // or the nav (REQ-YT-202 (h)).
            Key::Left if matches!(on, Line::Shelf(_)) && col == 0 => return KeyOut::None,
            Key::Left if col == 0 => {
                if !s.chips.is_empty() {
                    let chip = s.chip;
                    self.focus_chip(chip);
                } else {
                    self.zone = Zone::Nav(nav_i);
                }
                return KeyOut::None;
            }
            Key::Left => (line, col - 1),
            Key::Right => (line, (col + 1).min(len(on) - 1)),
            Key::Up if line == 0 => return KeyOut::Bar,
            Key::Up | Key::Down => {
                let next = if k == Key::Up { line - 1 } else { (line + 1).min(lines.len() - 1) };
                let to = lines[next];
                let col = match (on, to) {
                    (Line::Cards { .. }, Line::Cards { .. }) | (Line::Shelf(_), Line::Shelf(_)) => col,
                    _ => {
                        let x = middle(on, col);
                        (0..len(to)).min_by(|a, b| (middle(to, *a) - x).abs().total_cmp(&(middle(to, *b) - x).abs())).unwrap_or(0)
                    }
                };
                (next, col.min(len(to) - 1))
            }
            Key::Enter => {
                match on {
                    Line::Cards { start, .. } => self.activate(start + col),
                    Line::Shelf(k) => self.activate_short(k, col),
                }
                return KeyOut::None;
            }
            _ => return KeyOut::None,
        };
        match lines[to.0] {
            Line::Cards { start, .. } => (s.focus, s.shelf_focus) = (start + to.1, None),
            Line::Shelf(k) => s.shelf_focus = Some((k, to.1)),
        }
        s.reveal = true;
        KeyOut::None
    }

    /// `Enter` or a click on card `i` of Shorts shelf `k`: it plays as a video does, and no Short
    /// follows it (REQ-YT-203).
    pub fn activate_short(&mut self, k: usize, i: usize) {
        let card = self.secs.get(&self.cur).and_then(|s| s.shelves.get(k)?.shown.get(i)).map(|c| c.card.clone());
        let Some(card) = card else { return };
        if card.members_only {
            return self.block(&card.video_id);
        }
        self.from = self.short_thumbs.iter().find(|(at, _)| *at == (k, i)).map(|(_, r)| *r);
        self.play_card(card, None);
    }

    /// The card plays at once in the play overlay; this page stays (REQ-YT-150).
    fn play_card(&mut self, card: YtCard, list: Option<String>) {
        self.opened = Some(card.video_id.clone());
        let mut w = Watch::open_in(self.source.clone(), self.wake.clone(), self.threads, card, list, None, self.positions.clone());
        // The choice in use now: the source can have the one of the start.
        w.set_members_only(self.members_only);
        w.play_now();
        self.halt();
        self.kept = Some(w);
        self.pump_watch();
    }

    /// `Enter` or a click on item `i` of the main area.
    pub fn activate(&mut self, i: usize) {
        let cur = self.cur.clone();
        let Some(s) = self.secs.get(&cur) else { return };
        if let Some(p) = s.lists.get(i).cloned() {
            self.back.push(cur);
            self.log("youtube playlist open".into());
            self.show(Sec::Playlist(p.id));
            self.zone = Zone::Grid;
            return;
        }
        let Some(mut card) = s.cards.get(i).cloned() else { return };
        if card.members_only {
            return self.block(&card.video_id);
        }
        // The cards of a channel page have no channel name: it is the one of the page.
        if let Some(c) = self.channel().filter(|_| matches!(cur, Sec::Channel(_))) {
            (card.channel, card.channel_id) = (c.name().to_string(), Some(c.id.clone()));
        }
        self.from = self.thumbs.iter().find(|(k, _)| *k == i).map(|(_, r)| *r);
        // A video of a playlist page plays on in the list (REQ-YT-092).
        let list = if let Sec::Playlist(l) = cur { Some(l) } else { None };
        self.play_card(card, list);
    }

    /// Tests: the share of the progress bar of card `i` of the page shown.
    #[cfg(test)]
    pub fn share(&self, i: usize) -> Option<f32> {
        let c = &self.cards_of(&self.cur)[i];
        self.positions.progress(&c.video_id, c.served())
    }

    /// Tests: the service gives card `i` of the page shown these fields.
    #[cfg(test)]
    pub fn serve(&mut self, i: usize, served: Served) {
        let c = &mut self.secs.get_mut(&self.cur).unwrap().cards[i];
        (c.resume_secs, c.progress_pct, c.length_secs) = (served.resume_secs, served.progress_pct, served.length_secs);
    }

    /// Tests: the picture of card `i` in the last draw.
    #[cfg(test)]
    pub fn thumb(&self, i: usize) -> Rect {
        self.thumbs.iter().find(|(k, _)| *k == i).expect("a drawn card").1
    }

    /// Tests: the watch page of card `i`, opened by `expand`. Its own play does not start.
    #[cfg(test)]
    pub fn open_page(&mut self, i: usize) {
        self.keep_playing();
        let playing = self.kept.take();
        self.activate(i);
        self.kept.as_mut().expect("a card").take_play();
        self.expand();
        self.kept = playing;
    }

    /// The shown page is scrolled down: the top bar is black, not shaded (REQ-STY-002).
    pub fn scrolled(&self) -> bool {
        if let Some(w) = &self.watch {
            return w.scrolled();
        }
        self.secs.get(&self.cur).is_some_and(|s| s.scroll.pos(0) > 0.0)
    }

    /// The wheel, touchpad, drag and key events of this frame, for the scrolling of the shown
    /// page (REQ-YT-110). Before the window takes the keys, as a key stops a fling. `on`: false
    /// while a menu over the page takes the pointer. `t0`: the start of the program when the
    /// `[ui]` lines are on (`NFVIEW_UI_LAYOUT`).
    pub fn scroll_input(&mut self, ctx: &egui::Context, now: Instant, on: bool, t0: Option<Instant>) {
        let logs = if let Some(w) = self.watch.as_mut() {
            w.scroll_input(ctx, now, on, t0)
        } else if let Some(s) = self.secs.get_mut(&self.cur) {
            s.scroll.input(ctx, now, on, t0)
        } else {
            return;
        };
        self.logs.extend(logs);
    }

    // ---- the text of a page ----

    /// The heading of the shown page.
    pub fn heading(&self) -> String {
        match &self.cur {
            Sec::Home => "推薦影片".into(),
            Sec::Subs => "訂閱的最新影片".into(),
            Sec::Playlists => "播放清單".into(),
            Sec::Playlist(id) => self.secs.values().flat_map(|s| &s.lists).find(|p| p.id == *id).map_or_else(|| "播放清單".into(), |p| p.title.clone()),
            Sec::Search => "搜尋結果".into(),
            Sec::Channel(_) => self.channel().map(|c| c.name().to_string()).unwrap_or_default(),
        }
    }

    /// The status of the shown page: Some(text, hint) when no card is shown.
    pub fn status(&self) -> Option<(&'static str, &'static str)> {
        let Some(s) = self.secs.get(&self.cur) else {
            return (self.cur == Sec::Search).then_some((SEARCH_HINT, ""));
        };
        match s.load {
            Load::Loading => Some((LOADING, "")),
            Load::Failed(f) => Some(f.text()),
            Load::Ready if s.is_empty() && self.cur == Sec::Search => Some((NO_RESULT, "")),
            Load::Ready if s.is_empty() && s.nudge && self.cur == Sec::Home => Some((NUDGE, "")),
            Load::Ready if s.is_empty() && self.cur == Sec::Playlists => Some((EMPTY_LISTS, EMPTY_HINT)),
            Load::Ready if s.is_empty() && matches!(self.cur, Sec::Channel(_)) => Some((self.channel().map_or("", Channel::empty_text), "")),
            Load::Ready if s.is_empty() && !s.all.is_empty() && matches!(self.cur, Sec::Playlist(_)) => Some((ONLY_MEMBERS, "")),
            Load::Ready if s.is_empty() => Some((if s.history_off { HISTORY_OFF } else { EMPTY_FEED }, EMPTY_HINT)),
            Load::Ready => None,
        }
    }

    // ---- drawing ----

    /// Draw the pages in `area` (under the top bar) and apply the clicks. `tex` gives the texture
    /// of a picture (`id` is a stable key of it, then its address), or None while it loads. `now`:
    /// the time of the scroll animation, the one of `scroll_input`.
    pub fn draw(&mut self, ui: &mut egui::Ui, area: Rect, now: Instant, tex: &mut dyn FnMut(&egui::Context, &str, &str) -> Option<TextureId>) {
        self.view = area.size();
        self.thumbs.clear();
        if let Some(w) = self.watch.as_mut() {
            w.bar_focus = self.bar_focus;
            let out = w.draw(ui, area, now, tex);
            self.layout_line = w.layout_line.take();
            self.apply_watch(out);
            return;
        }
        let ctx = ui.ctx().clone();
        let p = ui.painter_at(area);
        // The left list.
        let nav = Rect::from_min_size(area.min, Vec2::new(self.nav_w(), area.height()));
        p.rect_filled(nav, 0.0, st::NAV_BG);
        let shown = self.nav_index();
        let mut pick = None;
        for (i, (_, label)) in NAV.iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(nav.left() + st::NAV_PAD, nav.top() + st::NAV_PAD + i as f32 * (st::NAV_ITEM_H + 4.0)), Vec2::new(nav.width() - 2.0 * st::NAV_PAD, st::NAV_ITEM_H));
            let resp = ui.interact(r, egui::Id::unique(("yt-nav", i)), Sense::click());
            let on = shown == Some(i);
            if on {
                p.rect_filled(r, st::NAV_RADIUS, st::NAV_SELECTED);
            } else if resp.hovered() {
                p.rect_filled(r, st::NAV_RADIUS, st::NAV_HOVER);
            }
            p.text(Pos2::new(r.left() + 18.0, r.center().y), Align2::LEFT_CENTER, *label, FontId::proportional(st::FONT_NAV), if on || resp.hovered() { Color32::WHITE } else { st::NAV_TEXT });
            if self.zone == Zone::Nav(i) && self.cur_focus_visible() {
                browse_home::focus_ring(&p, r, st::NAV_RADIUS);
            }
            if resp.clicked() {
                pick = Some(i);
            }
        }
        if let Some(i) = pick {
            self.keyed = false;
            self.pick_nav(i);
        }
        // The main area.
        let main = Rect::from_min_max(Pos2::new(nav.right(), area.top()), area.max);
        let mp = ui.painter_at(main);
        self.draw_main(ui, &ctx, main, &mp, now, tex);
        let (n, chip) = (self.chips().0.len(), self.chips().1);
        if self.has_chips()
            && let Some(l) = self.layout_line.as_mut()
        {
            l.push_str(&format!(" chips={n} chip={chip}"));
        }
    }

    /// The list has the keyboard focus ring (no ring while the bar has the focus).
    fn cur_focus_visible(&self) -> bool {
        self.keyed && !self.bar_focus && !self.editing
    }
}

/// Paint `text` at `pos`, wrapped at `width`, at most `rows` rows with an ellipsis. Returns the
/// height used.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_text(ui: &egui::Ui, p: &egui::Painter, pos: Pos2, text: &str, size: f32, color: Color32, width: f32, rows: usize) -> f32 {
    let mut job = egui::text::LayoutJob::simple(text.to_string(), FontId::proportional(size), color, width);
    job.wrap.max_rows = rows;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    let g = ui.fonts_mut(|f| f.layout_job(job));
    let h = g.size().y;
    p.galley(pos, g, color);
    h
}

/// The channel name of a card is a link to the channel page (REQ-YT-170 (a)): `name` is painted at
/// `pos` already, in one row at most `width` wide. With the pointer on it, it is white and
/// underlined. True: it was pressed. Call it after the widget of the card, which it covers.
#[allow(clippy::too_many_arguments)]
pub(crate) fn name_link(ui: &egui::Ui, p: &egui::Painter, clip: Rect, pos: Pos2, name: &str, font: FontId, width: f32, id: egui::Id) -> bool {
    let mut job = egui::text::LayoutJob::simple(name.to_string(), font, Color32::WHITE, width);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    let g = p.layout_job(job);
    let r = Rect::from_min_size(pos, g.size());
    let vis = r.expand2(Vec2::new(0.0, 2.0)).intersect(clip);
    if !vis.is_positive() {
        return false;
    }
    let resp = ui.interact(vis, id, Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.hovered() {
        p.galley(pos, g, Color32::WHITE);
        p.hline(r.x_range(), r.bottom() - 1.0, Stroke::new(1.0, Color32::WHITE));
    }
    resp.clicked()
}

/// A badge (length or count) at the bottom right of picture `thumb`.
pub(crate) fn badge(p: &egui::Painter, thumb: Rect, text: &str) {
    let g = p.layout_no_wrap(text.to_string(), FontId::proportional(st::FONT_BADGE), Color32::WHITE);
    let size = g.size() + Vec2::new(2.0 * st::BADGE_PAD_X, 2.0 * st::BADGE_PAD_Y);
    let r = Rect::from_min_size(Pos2::new(thumb.right() - st::BADGE_EDGE - size.x, thumb.bottom() - st::BADGE_EDGE - size.y), size);
    p.rect_filled(r, st::BADGE_RADIUS, st::BADGE_BG);
    p.galley(r.min + Vec2::new(st::BADGE_PAD_X, st::BADGE_PAD_Y), g, Color32::WHITE);
}

/// The watched share (0..=1) on the lower edge of a card picture (REQ-YT-161).
pub(crate) fn progress_bar(p: &egui::Painter, thumb: Rect, share: Option<f32>) {
    let Some(share) = share.filter(|s| *s > 0.0) else { return };
    let h = st::PROGRESS_H;
    let bar = Rect::from_min_size(Pos2::new(thumb.left(), thumb.bottom() - h), Vec2::new(thumb.width(), h));
    p.rect_filled(bar, 0.0, st::PROGRESS_REST);
    let done = Rect::from_min_size(bar.min, Vec2::new(bar.width() * share, h));
    p.rect_filled(done, 0.0, st::PROGRESS_DONE);
}

/// The picture box: the texture, or a grey box while it loads.
pub(crate) fn picture(p: &egui::Painter, r: Rect, tex: Option<TextureId>) {
    match tex {
        Some(t) => browse_home::rounded_image(p, t, r, st::RADIUS),
        None => {
            p.rect_filled(r, st::RADIUS, st::THUMB_BG);
        }
    }
}

/// Scrolling of the YouTube pages (Y-SCROLL-PARITY, REQ-YT-110 to 112,
/// `docs/design/Y-SCROLL-PARITY.md`): the wheel, the touchpad, a drag and the arrow keys move a
/// page as they move the home page of the window. The curves, the speeds and the gestures are the
/// ones of `browse_scroll`; the rules here are the ones of `App::flick_input`, `release` and
/// `wheel_inertia` in `browse.rs` for `Scroller::Page`.
pub(crate) mod yscroll {
    use crate::browse_pagekeys::PageKey;
    use crate::browse_scroll::{self as bs, Flick, Gesture, Origin, ScrollAnim, Src, Under};
    use crate::theme::{flick, scroll::STEP};
    use eframe::egui::{self, Event, MouseWheelUnit, PointerButton, Pos2, Rect, TouchPhase};
    use std::time::{Duration, Instant};

    /// One part of a page that scrolls up and down on its own.
    #[derive(Debug)]
    struct Pane {
        /// Its name in the `[ui]` lines.
        name: &'static str,
        anim: ScrollAnim,
        /// The position of this frame.
        pos: f32,
        /// The last position: the content height less the view height, from the last draw.
        max: f32,
        /// Where it was drawn last. None: nothing to scroll.
        rect: Option<Rect>,
    }

    impl Pane {
        /// `to` between the top and the end of the content.
        fn keep(&self, to: f32) -> f32 {
            to.clamp(0.0, self.max)
        }
    }

    /// Pane 0 rests between two rows (REQ-YT-182, `docs/design/Y-HOME-STYLE.md` section 4). The
    /// movement starts this long after the last scroll input or the end of a fling, and takes
    /// `ALIGN` (with a frame between them: 350 ms).
    const REST: Duration = Duration::from_millis(150);
    const ALIGN: Duration = Duration::from_millis(180);

    /// The `N` panes of a page and its gesture. The one under the pointer scrolls; the first one
    /// when there is none.
    #[derive(Debug)]
    pub struct Scroll<const N: usize> {
        panes: [Pane; N],
        /// Pane 0 has rows: their height, and the position with the last loaded row at the lower
        /// edge. None: it stops anywhere.
        rows: Option<(f32, f32)>,
        /// The rows are not all as high (a Shorts shelf): where each one starts, and the other
        /// height, `set_lines`. Empty: all are `rows.0` high.
        stops: Vec<f32>,
        other_h: f32,
        /// The last scroll input of pane 0, or the last frame of its movement. None: it rests
        /// between two rows, or is on the way (`aligning`, or a page key).
        touched: Option<Instant>,
        aligning: bool,
        /// Where the page key that moves pane 0 goes. It is kept in the frame in which another key
        /// stops that movement: the key can leave the page (`halt`).
        paged: Option<f32>,
        flick: Flick,
        /// The pane of the gesture.
        on: usize,
        /// The start of the program when the `[ui]` lines are on.
        t0: Option<Instant>,
        logs: Vec<String>,
    }

    impl<const N: usize> Scroll<N> {
        pub fn new(names: [&'static str; N]) -> Self {
            Scroll { panes: names.map(|name| Pane { name, anim: ScrollAnim::at(0.0), pos: 0.0, max: 0.0, rect: None }), rows: None, stops: Vec::new(), other_h: 0.0, touched: None, aligning: false, paged: None, flick: Flick::default(), on: 0, t0: None, logs: Vec::new() }
        }

        /// The position of pane `i` in this frame.
        pub fn pos(&self, i: usize) -> f32 {
            self.panes[i].pos
        }

        /// Where pane `i` goes.
        pub fn target(&self, i: usize) -> f32 {
            self.panes[i].anim.target()
        }

        /// The release of this frame ended a drag, or the press of it stopped a fling of a drag
        /// or the touchpad: the clicks on the page are dropped (REQ-YT-112 (d)).
        pub fn no_click(&self) -> bool {
            self.flick.no_click
        }

        /// Everything stops where it is. Pane 0 with rows, when it moves or still has to go to a
        /// row, is there at once: nothing moves on the way back (REQ-YT-112 (e)). During a page key
        /// that is the row the key goes to, else the nearest one.
        pub fn halt(&mut self) {
            let p = &self.panes[0];
            let (at, moves) = (p.pos, self.aligning || self.touched.is_some() || p.anim.running());
            let to = if self.aligning { p.anim.target() } else { self.rest(self.paged.unwrap_or(at)) };
            for p in &mut self.panes {
                p.anim.jump(p.pos);
            }
            if self.rows.is_some() && moves && to != at {
                let p = &mut self.panes[0];
                p.anim.jump(to);
                p.pos = to;
                self.ui(|_| format!("youtube halt rest pos={at:.2} to={to:.2}"));
            }
            (self.touched, self.aligning, self.paged) = (None, false, None);
            self.flick = Flick::default();
        }

        /// Tests: pane 0 still has to go to a row, or is on the way.
        #[cfg(test)]
        pub fn unsettled(&self) -> bool {
            self.touched.is_some() || self.aligning
        }

        /// Pane `i` of `old`, where it is; what moves it goes on.
        pub fn take_pane(&mut self, i: usize, mut old: Self) {
            std::mem::swap(&mut self.panes[i], &mut old.panes[i]);
        }

        /// Pane 0 has rows `h` apart, the first one at 0, and with the last loaded row at the
        /// lower edge it is at `end`. Before `place`. Another height (the window changed): the
        /// same row stays at the top.
        pub fn set_rows(&mut self, h: f32, end: f32, now: Instant) {
            self.set_lines(h, 0.0, Vec::new(), end, now);
        }

        /// `set_rows` with a line of another height, `other`, between rows of `h`: `stops` is
        /// where each line starts, in order.
        pub fn set_lines(&mut self, h: f32, other: f32, stops: Vec<f32>, end: f32, now: Instant) {
            if let Some((old, _)) = self.rows
                && (old != h || (!self.stops.is_empty() && !stops.is_empty() && self.other_h != other))
            {
                let at = self.panes[0].anim.pos(now);
                // The same line stays at the top.
                let i = self.stops.partition_point(|s| *s <= at).saturating_sub(1);
                let to = match (self.stops.get(i..i + 2), stops.get(i..i + 2)) {
                    (Some(a), Some(b)) if a[1] > a[0] => b[0] + (at - a[0]) / (a[1] - a[0]) * (b[1] - b[0]),
                    _ => at / old * h,
                };
                self.panes[0].anim.jump(to);
                (self.touched, self.aligning, self.paged) = (Some(now), false, None);
            }
            self.rows = Some((h, end.max(0.0)));
            (self.stops, self.other_h) = (stops, other);
        }

        /// The first start of a line at `x` or under it. Infinite: none.
        fn line_from(&self, x: f32, h: f32) -> f32 {
            if self.stops.is_empty() {
                return (x / h).ceil() * h;
            }
            self.stops.get(self.stops.partition_point(|s| *s < x)).copied().unwrap_or(f32::INFINITY)
        }

        /// The last start of a line at `x` or over it.
        fn line_to(&self, x: f32, h: f32) -> f32 {
            if self.stops.is_empty() {
                return (x / h).floor() * h;
            }
            self.stops[..self.stops.partition_point(|s| *s <= x)].last().copied().unwrap_or(0.0)
        }

        /// Where pane 0 rests near `x`: the nearest place between two rows, or an end of the page;
        /// up when two are as near. `x` itself without rows.
        pub fn rest(&self, x: f32) -> f32 {
            let Some((h, end)) = self.rows else { return x };
            let max = self.panes[0].max;
            let mut stops = [self.line_to(x, h), self.line_from(x, h), end, max];
            stops.sort_by(f32::total_cmp);
            let near = |a: f32, b: f32| if (b - x).abs() < (a - x).abs() - 0.01 { b } else { a };
            stops.into_iter().filter(|s| *s <= max).reduce(near).unwrap_or(max)
        }

        /// A scroll input on pane `i`: the way to a row ends where it is, and the wait starts again.
        fn touch(&mut self, i: usize, now: Instant) {
            if i != 0 || self.rows.is_none() {
                return;
            }
            if std::mem::take(&mut self.aligning) {
                let p = &mut self.panes[0];
                p.anim.jump(p.anim.pos(now));
            }
            self.touched = Some(now);
            self.paged = None;
        }

        /// Pane 0 stopped, and nothing holds it: after `REST` it goes to the nearest row.
        fn align(&mut self, ctx: &egui::Context, now: Instant) {
            let Some(since) = self.touched else { return };
            // The next event wakes the window.
            if self.flick.g.is_some() {
                return;
            }
            if self.panes[0].anim.running() {
                self.touched = Some(now);
                return;
            }
            let due = since + REST;
            if now < due {
                ctx.request_repaint_after(due - now);
                return;
            }
            self.touched = None;
            let at = self.panes[0].anim.pos(now);
            let to = self.rest(at);
            if to != at {
                let p = &mut self.panes[0];
                p.anim.hold(at, to);
                p.anim.snap(ALIGN, now);
                self.aligning = true;
                ctx.request_repaint();
            }
        }

        /// Tests: pane `i` at its end.
        #[cfg(test)]
        pub fn jump_end(&mut self, i: usize) {
            let p = &mut self.panes[i];
            p.anim.jump(p.max);
        }

        /// Nothing to scroll until `place`.
        pub fn clear(&mut self) {
            for p in &mut self.panes {
                p.rect = None;
            }
        }

        /// Pane `i` is drawn in `rect` with `content` points of content. More content (the next
        /// page) changes neither the position nor the target; when it got shorter, the position
        /// is kept in range.
        pub fn place(&mut self, i: usize, rect: Rect, content: f32, now: Instant) {
            let p = &mut self.panes[i];
            p.rect = Some(rect);
            p.max = (content - rect.height()).max(0.0);
            p.pos = p.anim.pos(now);
            if p.pos > p.max {
                p.anim.jump(p.max);
                p.pos = p.max;
            } else if p.anim.target() > p.max {
                p.anim.scroll_to(p.max, STEP, now);
            }
        }

        /// A key moved the focus to an item of pane `i` from `top` to `bottom` in its content:
        /// scroll until it is in view (REQ-YT-111). Counted from the target, so quick keys add up.
        pub fn reveal(&mut self, i: usize, top: f32, bottom: f32, now: Instant) {
            let (at, view) = (self.target(i), self.view(i));
            if top < at {
                self.key_to(i, top, now);
            } else if let Some((h, end)) = self.rows.filter(|_| i == 0) {
                if bottom > at + view {
                    // The first place between two rows with the item in view, not past its top.
                    let to = bottom - view;
                    let stop = [self.line_from(to, h), end, self.panes[0].max].into_iter().filter(|s| *s >= to).fold(top, f32::min);
                    self.key_to(i, stop, now);
                }
            } else if bottom > at + view {
                self.key_to(i, bottom - view + crate::theme::youtube::BOTTOM_PAD / 2.0, now);
            }
        }

        /// A key scrolls pane `i` to `to`.
        pub fn key_to(&mut self, i: usize, to: f32, now: Instant) {
            self.touch(i, now);
            let p = &mut self.panes[i];
            p.anim.scroll_to(p.keep(to), STEP, now);
        }

        /// Where `Page Up` or `Page Down` goes from `from` on pane 0 with rows (REQ-PLAY-079): the
        /// farthest place between two rows within one view, down also an end of the page. A view
        /// lower than a row: the next row. None: no rows, or another key.
        fn page_stop(&self, k: PageKey, from: f32) -> Option<f32> {
            let (h, end) = self.rows?;
            let (max, to) = (self.panes[0].max, k.target(from, self.view(0), end));
            match k {
                PageKey::PageUp => {
                    Some(self.line_from(to - 0.01, h).min(self.line_to(from - 0.01, h)).max(0.0))
                }
                PageKey::PageDown => {
                    let row = self.line_to(to + 0.01, h);
                    // Past `from`: the line after the one at it.
                    let next = self.line_from(self.line_to(from + 0.01, h).max(from + 0.02), h);
                    let ends = [end, max].into_iter().filter(|e| *e <= to);
                    Some(ends.fold(row.max(next), f32::max).min(max))
                }
                PageKey::Home | PageKey::End => None,
            }
        }

        /// Page key `k` on pane `i`, which `End` scrolls to `end`: the target before and after it.
        /// On pane 0 with rows the target is a place to rest, so nothing moves after it.
        pub fn page_key(&mut self, i: usize, k: PageKey, end: f32, now: Instant) -> (f32, f32) {
            self.touch(i, now);
            let (old, view) = (self.target(i), self.view(i));
            let from = self.panes[i].anim.page_from(k.target(0.0, view, 0.0), now);
            let stop = if i == 0 { self.page_stop(k, from) } else { None };
            let p = &mut self.panes[i];
            let to = p.keep(stop.unwrap_or_else(|| k.target(from, view, end.max(old))));
            p.anim.page_to(to, now);
            if i == 0 && self.rows.is_some() {
                self.paged = Some(to);
            }
            // `End` keeps a place in the row of skeletons, which can be between two stops.
            if i == 0 && (self.rest(to) - to).abs() < 0.5 {
                self.touched = None;
            }
            (old, to)
        }

        /// The pane under the pointer.
        pub fn hovered(&self, ctx: &egui::Context) -> Option<usize> {
            self.pane_under(ctx.input(|i| i.pointer.latest_pos()))
        }

        /// The height of the view of pane `i`.
        pub fn view(&self, i: usize) -> f32 {
            self.panes[i].rect.map_or(0.0, |r| r.height())
        }

        /// After the panes took their positions: the `[ui] scroll` lines, the end of the finished
        /// animations, and the next frame while one runs (none after that: idle CPU).
        pub fn end_frame(&mut self, ctx: &egui::Context, now: Instant) {
            for i in 0..N {
                self.end_pane(i, ctx, now);
            }
        }

        /// `end_frame` of pane `i` only.
        pub fn end_pane(&mut self, i: usize, ctx: &egui::Context, now: Instant) {
            let p = &mut self.panes[i];
            if self.t0.is_some()
                && let Some(f) = p.anim.frame(now)
            {
                eprintln!("{}", bs::log_line(p.name, f, 1.0));
            }
            let runs = p.anim.settle(now);
            if runs {
                ctx.request_repaint();
            }
            if i == 0 {
                self.aligning &= runs;
                self.align(ctx, now);
            }
        }

        fn pane_under(&self, at: Option<Pos2>) -> Option<usize> {
            at.and_then(|q| self.panes.iter().position(|p| p.rect.is_some_and(|r| r.contains(q))))
        }

        /// The pane at `at`, else the first one.
        fn pane_at(&self, at: Option<Pos2>) -> usize {
            self.pane_under(at).unwrap_or(0)
        }

        /// One `[ui]` line, when they are on. `line` gets the seconds since the start of a time.
        fn ui(&self, line: impl FnOnce(&dyn Fn(Instant) -> f64) -> String) {
            if let Some(t0) = self.t0 {
                eprintln!("[ui] {}", line(&|t| t.saturating_duration_since(t0).as_secs_f64()));
            }
        }

        /// The events of this frame (`Yt::scroll_input`). Returns the log lines.
        pub fn input(&mut self, ctx: &egui::Context, now: Instant, on: bool, t0: Option<Instant>) -> Vec<String> {
            self.t0 = t0;
            self.flick.no_click = false;
            if !self.panes[0].anim.running() {
                self.paged = None;
            }
            if on && self.panes.iter().any(|p| p.rect.is_some()) {
                self.events(ctx, now);
            } else {
                self.flick = Flick::default();
            }
            for p in &mut self.panes {
                p.pos = p.anim.pos(now);
            }
            std::mem::take(&mut self.logs)
        }

        /// What is under `at`, for a gesture.
        fn under(&self, at: Option<Pos2>) -> Under {
            Under { page: self.panes[self.pane_at(at)].rect.is_some(), row: None, ep: false }
        }

        fn events(&mut self, ctx: &egui::Context, now: Instant) {
            let line_px = ctx.options(|o| o.input_options.line_scroll_speed);
            let (events, hover, down) = ctx.input(|i| (i.events.clone(), i.pointer.latest_pos(), i.pointer.primary_down()));
            // The release went to a screen over the page: that drag is over.
            let released = |e: &Event| matches!(e, Event::PointerButton { button: PointerButton::Primary, pressed: false, .. });
            if !down && self.flick.g.as_ref().is_some_and(|g| !g.pad) && !events.iter().any(released) {
                self.flick.g = None;
            }
            // The touchpad fingers left without `End` (lead decision 115).
            if let Some(last) = self.flick.g.as_ref().filter(|g| g.pad).map(|g| g.last) {
                let due = last + flick::PAN_TIMEOUT;
                if now >= due {
                    self.release(Src::Timeout, last, now);
                } else {
                    ctx.request_repaint_after(due - now);
                }
            }
            let page_px = self.panes[self.pane_at(hover)].rect.map_or(0.0, |r| r.height());
            // The wheel of this frame, points and lines: up is positive.
            let (mut dy, mut dx, mut py) = (0.0, 0.0, 0.0);
            for e in events {
                let pad = self.flick.g.as_ref().is_some_and(|g| g.pad);
                match e {
                    Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, .. } => {
                        // A press on a wheel movement stops it and still clicks (DEF-FLING-CLICK).
                        self.flick.stopped = self.stop_flings(now) == Some(Origin::Drag);
                        self.flick.g = None;
                        if let Some(i) = self.pane_under(Some(pos)) {
                            self.take_hold(i, now);
                            self.flick.g = Some(Gesture::press(pos.to_vec2(), self.under(Some(pos)), now));
                        }
                    }
                    Event::PointerMoved(pos) if !pad => self.drag_move(pos.to_vec2(), now),
                    Event::PointerButton { button: PointerButton::Primary, pressed: false, .. } => {
                        if !pad {
                            self.release(Src::Drag, now, now);
                        }
                        self.flick.no_click |= self.flick.stopped;
                        self.flick.stopped = false;
                    }
                    Event::MouseWheel { phase: TouchPhase::Start, .. } => {
                        self.stop_flings(now);
                        self.take_hold(self.pane_at(hover), now);
                        self.flick.g = Some(Gesture::pan(self.under(hover), now));
                    }
                    Event::MouseWheel { phase: TouchPhase::Move, unit, delta, .. } if pad => {
                        let d = delta
                            * match unit {
                                MouseWheelUnit::Point => 1.0,
                                MouseWheelUnit::Line => line_px,
                                MouseWheelUnit::Page => page_px,
                            };
                        self.ui(|t| format!("pan dx={:.1} dy={:.1} t={:.3}", d.x, d.y, t(now)));
                        let cur = self.flick.g.as_ref().map_or(d, |g| g.cur() + d);
                        self.drag_move(cur, now);
                    }
                    Event::MouseWheel { .. } if pad => self.release(Src::Ended, now, now),
                    Event::MouseWheel { unit, delta, modifiers, .. } => {
                        // Steps (to tell sideways from up and down) and points of one unit.
                        let (f, px) = match unit {
                            MouseWheelUnit::Point => (1.0 / 50.0, 1.0),
                            MouseWheelUnit::Line => (1.0, bs::WHEEL_NOTCH),
                            MouseWheelUnit::Page => (3.0, page_px),
                        };
                        if modifiers.shift || delta.x.abs() > delta.y.abs() {
                            self.stop_flings(now);
                        }
                        if modifiers.shift {
                            dx += (delta.x + delta.y) * f;
                        } else {
                            (dy, dx, py) = (dy + delta.y * f, dx + delta.x * f, py + delta.y * px);
                        }
                    }
                    // The page keys add to the movement of the page (REQ-PLAY-079).
                    ref e if PageKey::pressed(e) => {}
                    Event::Key { pressed: true, .. } => {
                        let to = self.paged;
                        self.stop_flings(now);
                        self.paged = to;
                    }
                    _ => {}
                }
            }
            if py != 0.0 && dy.abs() >= dx.abs() {
                self.wheel(self.pane_at(hover), -py, now);
            }
        }

        /// The hand is on pane `i`: a movement to a row stops there.
        fn take_hold(&mut self, i: usize, now: Instant) {
            self.on = i;
            if self.aligning {
                self.touch(i, now);
            }
        }

        /// `d` points of the wheel, forward positive (`App::wheel_inertia`).
        fn wheel(&mut self, i: usize, d: f32, now: Instant) {
            self.touch(i, now);
            let p = &mut self.panes[i];
            if p.rect.is_none() {
                return;
            }
            let (base, from) = p.anim.wheel_from(d, 1.0, now);
            p.anim.wheel_to(p.keep(from + d), base, 1.0, now);
        }

        /// The gesture moved to `cur`: past the threshold the pane follows it (`App::drag_move`).
        fn drag_move(&mut self, cur: egui::Vec2, now: Instant) {
            let p = &mut self.panes[self.on];
            let Some(g) = self.flick.g.as_mut() else { return };
            let decided = g.to(cur, now);
            if decided.is_some() {
                g.start = p.anim.pos(now);
            }
            let to = g.start + g.offset();
            if let Some(Some(_)) = g.on {
                p.anim.jump(p.keep(to));
                self.touch(self.on, now);
            }
            if let Some(d) = decided {
                let what = match d {
                    Some(_) => self.panes[self.on].name,
                    None => "none",
                };
                self.ui(|t| format!("drag {what} t={:.3}", t(now)));
            }
        }

        /// The gesture ended; its speed is taken up to `end` (`App::release`).
        fn release(&mut self, src: Src, end: Instant, now: Instant) {
            let Some(g) = self.flick.g.take() else { return };
            if !g.pad {
                self.flick.no_click = g.on.is_some();
            }
            if self.touched.is_some() {
                self.touch(self.on, now);
            }
            let Some(Some(_)) = g.on else { return };
            let v = g.speed(end, flick::SPEED_WINDOW).clamp(-flick::MAX_SPEED, flick::MAX_SPEED);
            self.ui(|t| format!("fling v={:.0} src={} t={:.3} last={:.3}", v.abs(), src.name(), t(now), t(g.last)));
            let p = &mut self.panes[self.on];
            let at = p.anim.pos(now);
            self.logs.push(format!("youtube drag end {} pos={at:.1} v={v:.0} src={}", p.name, src.name()));
            if v.abs() < flick::MIN_SPEED {
                return;
            }
            let to = p.keep(bs::fling_end(at, v, flick::FLING));
            p.anim.fling(to, bs::fling_time(at, to, v, flick::FLING), now);
        }

        /// Stop every fling and wheel movement where it is (`App::stop_flings`): what started it.
        fn stop_flings(&mut self, now: Instant) -> Option<Origin> {
            let mut any = None;
            if self.panes[0].anim.origin().is_some() {
                self.touch(0, now);
            }
            for p in &mut self.panes {
                let Some(o) = p.anim.origin() else { continue };
                any = Some(if any == Some(Origin::Drag) { Origin::Drag } else { o });
                p.anim.jump(p.keep(p.anim.pos(now)));
            }
            if let Some(o) = any {
                self.logs.push(format!("youtube fling stop src={}", o.name()));
            }
            any
        }
    }
}

/// The skeleton cards of a page that waits for its answer (REQ-YT-101, REQ-YT-102;
/// `docs/design/Y-PROGRESSIVE-LOAD-GRID.md`). The sizes of a real card, no text, no click.
pub(crate) mod skel {
    use super::*;

    /// The grey of a skeleton box at the dark and the light end of the pulse.
    pub const DARK: u8 = 32;
    pub const LIGHT: u8 = 46;
    /// One pulse (dark, light, dark) takes this many seconds.
    pub const PERIOD: f64 = 1.6;
    /// Redraw every this many milliseconds while a skeleton shows.
    pub const FRAME_MS: u64 = 33;
    /// A text bar: height, corner radius, the space between two bars.
    pub const BAR_H: f32 = 14.0;
    pub const BAR_RADIUS: f32 = 4.0;
    pub const BAR_GAP: f32 = 8.0;
    /// The widths of the bars as a part of the text width: title 1, title 2, channel, stats.
    pub const BARS: [f32; 4] = [1.0, 0.7, 0.45, 0.3];

    /// How many skeleton cards fill one screen of `body_h` points in a main area `main_w` wide:
    /// the grid pages, a whole number of rows; the search page, a number of rows.
    pub fn count(sec: &Sec, main_w: f32, body_h: f32) -> usize {
        match sec {
            Sec::Search => return (body_h / search_row_h()).ceil().max(1.0) as usize,
            Sec::Home => {
                let m = home::cards(main_w);
                return m.cols * ((body_h - home::ROW_GAP) / m.row_h).ceil().max(1.0) as usize;
            }
            _ => {}
        }
        let m = metrics(main_w);
        m.cols * (body_h / m.row_h).ceil().max(1.0) as usize
    }

    /// The grey at `time` (seconds).
    pub fn color(time: f64) -> Color32 {
        let k = (1.0 - (time * std::f64::consts::TAU / PERIOD).cos()) / 2.0;
        Color32::from_gray((DARK as f64 + (LIGHT - DARK) as f64 * k).round() as u8)
    }

    fn bars(p: &egui::Painter, x: f32, mut y: f32, w: f32, n: usize, c: Color32) {
        for k in BARS.iter().take(n) {
            p.rect_filled(Rect::from_min_size(Pos2::new(x, y), Vec2::new((w * k).max(8.0), BAR_H)), BAR_RADIUS, c);
            y += BAR_H + BAR_GAP;
        }
    }

    /// One card of a grid page at `(x, y)`: the picture box and 4 bars.
    pub fn card(p: &egui::Painter, x: f32, y: f32, m: &Metrics, c: Color32) {
        p.rect_filled(Rect::from_min_size(Pos2::new(x, y), Vec2::new(m.card_w, m.thumb_h)), st::RADIUS, c);
        bars(p, x, y + m.thumb_h + st::TEXT_TOP + 3.0, m.card_w, 4, c);
    }

    /// One card of the home at `(x, y)`: the picture box, the circle and 4 bars at its right.
    pub fn home_card(p: &egui::Painter, x: f32, y: f32, m: &home::Cards, c: Color32) {
        p.rect_filled(Rect::from_min_size(Pos2::new(x, y), m.thumb), st::RADIUS, c);
        let tx = x + m.thumb.x + m.text_gap;
        p.circle_filled(Pos2::new(tx + home::AVATAR / 2.0, y + home::TEXT_TOP + home::AVATAR / 2.0), home::AVATAR / 2.0, c);
        let tx = tx + home::AVATAR + home::AVATAR_GAP;
        bars(p, tx, y + 8.0, x + m.card_w - tx, 4, c);
    }

    /// One row of the search page at `(x, y)`: the picture box and 3 bars at its right.
    pub fn row(p: &egui::Painter, x: f32, y: f32, main_w: f32, c: Color32) {
        let thumb_h = (st::SEARCH_THUMB_W * 9.0 / 16.0).round();
        p.rect_filled(Rect::from_min_size(Pos2::new(x, y), Vec2::new(st::SEARCH_THUMB_W, thumb_h)), st::RADIUS, c);
        let tx = x + st::SEARCH_THUMB_W + st::SEARCH_GAP;
        bars(p, tx, y + 4.0, (main_w - 2.0 * st::PAD - st::SEARCH_THUMB_W - st::SEARCH_GAP).max(40.0), 3, c);
    }
}

impl Yt {
    /// The pulse colour now, and the next redraw.
    fn skeleton_color(ctx: &egui::Context) -> Color32 {
        ctx.request_repaint_after(std::time::Duration::from_millis(skel::FRAME_MS));
        skel::color(ctx.input(|i| i.time))
    }

    /// REQ-YT-101: the page waits for its first answer. Skeleton cards fill the body.
    fn draw_skeleton(&mut self, ctx: &egui::Context, main: Rect, body: Rect, p: &egui::Painter) {
        let n = skel::count(&self.cur, main.width(), body.height());
        let c = Self::skeleton_color(ctx);
        let bp = p.with_clip_rect(body.intersect(p.clip_rect()));
        let (mt, hm) = (metrics(main.width()), home::cards(main.width()));
        for i in 0..n {
            if self.cur == Sec::Search {
                skel::row(&bp, main.left() + st::PAD, body.top() + i as f32 * search_row_h(), main.width(), c);
            } else if self.cur == Sec::Home {
                let (row, col) = (i / hm.cols, i % hm.cols);
                skel::home_card(&bp, main.left() + hm.pad + col as f32 * (hm.card_w + hm.col_gap), body.top() + home::ROW_GAP + row as f32 * hm.row_h, &hm, c);
            } else {
                let (row, col) = (i / mt.cols, i % mt.cols);
                skel::card(&bp, main.left() + st::PAD + col as f32 * (mt.card_w + st::GAP), body.top() + row as f32 * mt.row_h, &mt, c);
            }
        }
        let name = self.cur.name();
        self.layout_line = Some(format!("[ui] layout youtube page={name} skeleton={n}"));
        if let Some(s) = self.secs.get_mut(&self.cur).filter(|s| !s.skeleton_logged) {
            s.skeleton_logged = true;
            self.log(format!("youtube load page={name} step=skeleton"));
        }
    }

    fn draw_main(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, main: Rect, p: &egui::Painter, now: Instant, tex: &mut dyn FnMut(&egui::Context, &str, &str) -> Option<TextureId>) {
        let cur = self.cur.clone();
        self.note_first_card();
        let mut page_keys = Vec::new();
        if let Some(s) = self.secs.get_mut(&cur) {
            page_keys = std::mem::take(&mut s.page_keys);
            // No drag starts on a page without cards; `place` below sets it.
            s.scroll.clear();
        }
        let mut head_h = st::HEAD_H;
        let on_home = cur == Sec::Home;
        if on_home {
            // No heading: the cards start under the top bar (REQ-YT-181 (a)).
            head_h = 0.0;
        } else if cur == Sec::Search {
            self.draw_field(ui, main);
        } else if self.shows_channel() {
            head_h = channel::HEAD_H;
            let ring = match self.zone {
                Zone::Head(h) if self.cur_focus_visible() => Some(h),
                _ => None,
            };
            let head = Rect::from_min_size(main.min, Vec2::new(main.width(), head_h));
            if let Some(h) = self.channel().and_then(|c| c.draw(ui, head, ring, tex)) {
                self.keyed = false;
                self.head_pick(h);
                // The page under it, or the other tab, is drawn at the next frame.
                ctx.request_repaint();
                return;
            }
        } else {
            p.text(Pos2::new(main.left() + st::PAD, main.top() + st::HEAD_H / 2.0), Align2::LEFT_CENTER, self.heading(), FontId::proportional(st::FONT_HEAD), Color32::WHITE);
        }
        let mut body = Rect::from_min_max(Pos2::new(main.left(), main.top() + head_h), main.max);
        if self.login_notice {
            let strip = Rect::from_min_size(body.min, Vec2::new(body.width(), NOTICE_H));
            p.rect_filled(strip, 0.0, st::SEARCH_BG);
            p.text(Pos2::new(main.left() + st::PAD, strip.center().y), Align2::LEFT_CENTER, LOGIN_EXPIRED, FontId::proportional(st::FONT_HINT), Color32::WHITE);
            let btn = Rect::from_center_size(Pos2::new(strip.right() - st::PAD - 50.0, strip.center().y), Vec2::new(100.0, NOTICE_H - 10.0));
            if ui.put(btn, egui::Button::new(RELOGIN_BUTTON)).clicked() {
                self.relogin_clicked();
            }
            body.min.y += NOTICE_H;
        }
        if self.has_chips() {
            let top = main.top() + st::NAV_PAD + NAV.len() as f32 * (st::NAV_ITEM_H + 4.0) - 4.0 + home::CHIPS_GAP;
            self.draw_chips(ui, Rect::from_min_max(Pos2::new(main.left() - home::NAV_W, top.min(main.bottom())), Pos2::new(main.left(), main.bottom())), now);
        }
        if cur == Sec::Home && self.status().is_none() && self.secs.get(&cur).is_some_and(|s| s.nudge) {
            let strip = Rect::from_min_size(body.min, Vec2::new(body.width(), NOTICE_H));
            p.rect_filled(strip, 0.0, st::SEARCH_BG);
            p.text(Pos2::new(main.left() + st::PAD, strip.center().y), Align2::LEFT_CENTER, NUDGE, FontId::proportional(st::FONT_HINT), Color32::WHITE);
            body.min.y += NOTICE_H;
        }
        if self.secs.get(&cur).is_some_and(|s| s.load == Load::Loading) {
            self.draw_skeleton(ctx, main, body, p);
            return;
        }
        if let Some((text, hint)) = self.status() {
            let c = body.center();
            let big = if text == LOADING || text == SEARCH_HINT || text == NO_RESULT || text == EMPTY_FEED || text == EMPTY_LISTS || text == HISTORY_OFF || text == ONLY_MEMBERS || text == NUDGE || text == channel::NO_VIDEOS { st::TEXT_DIM } else { Color32::WHITE };
            p.text(Pos2::new(c.x, c.y - if hint.is_empty() { 0.0 } else { 16.0 }), Align2::CENTER_CENTER, text, FontId::proportional(st::FONT_STATUS), big);
            if !hint.is_empty() {
                p.text(Pos2::new(c.x, c.y + 20.0), Align2::CENTER_CENTER, hint, FontId::proportional(st::FONT_HINT), st::TEXT_DIM);
            }
            if self.secs.get(&cur).is_some_and(|s| s.load == Load::Failed(Fail::NotLoggedIn)) {
                let btn = Rect::from_center_size(Pos2::new(c.x, c.y + 64.0), Vec2::new(100.0, NOTICE_H - 6.0));
                if ui.put(btn, egui::Button::new(LOGIN_BUTTON)).clicked() {
                    self.relogin_clicked();
                }
            }
            self.layout_line = Some(format!("[ui] layout youtube page={} status={}", cur.name(), text));
            return;
        }
        let bp = ui.painter_at(body);
        let search = cur == Sec::Search;
        let (mt, hm) = (metrics(main.width()), home::cards(main.width()));
        let (cols, row_h) = if search {
            (1, search_row_h())
        } else if on_home {
            (hm.cols, hm.row_h)
        } else {
            (mt.cols, mt.row_h)
        };
        // The space over the first row, under a row, and under the last one.
        let (above, gap, under) = if on_home { (home::ROW_GAP, home::ROW_GAP, -home::ROW_GAP) } else { (0.0, st::ROW_GAP, st::BOTTOM_PAD) };
        let bar = self.bar_focus;
        let editing = self.editing;
        let ring = self.zone == Zone::Grid && self.keyed && !editing && !bar;
        let view_h = body.height();
        let Some(s) = self.secs.get_mut(&cur) else { return };
        let lists = !s.lists.is_empty();
        let n = s.len();
        s.focus = s.focus.min(n.saturating_sub(1));
        let shelf_w = main.width() - 2.0 * hm.pad;
        let sh = shorts::shelf(shelf_w);
        let lines = lines(n, cols, &s.shelves);
        let shelves = lines.iter().filter(|l| matches!(l, Line::Shelf(_))).count();
        // The top of each line, from the space over the first one.
        let height = |l: &Line| if matches!(l, Line::Shelf(_)) { sh.height + gap } else { row_h };
        let mut lines_h = 0.0;
        let tops: Vec<f32> = lines
            .iter()
            .map(|l| {
                let top = lines_h;
                lines_h += height(l);
                top
            })
            .collect();
        // The focus stays on a card that is there; a page of shelves only has it on the first one.
        s.shelf_focus = s.shelf_focus.and_then(|(k, i)| Some((k, i.min(s.shelves.get(k)?.shown.len().checked_sub(1)?))));
        if n == 0 && s.shelf_focus.is_none() {
            s.shelf_focus = lines.iter().find_map(|l| if let Line::Shelf(k) = l { Some((*k, 0)) } else { None });
        }
        // The next page is on its way: one more row, of skeletons (REQ-YT-102).
        // An empty next page that is followed by another one keeps that row, so the page does not
        // jump up between the two (REQ-YT-112 (b)).
        let end_h = if s.ended() { END_H } else { 0.0 };
        // The end of the page is near: the next page (REQ-YT-062).
        // A shelf at the end keeps its lower line in view.
        let under = if on_home && matches!(lines.last(), Some(Line::Shelf(_))) { 0.0 } else { under };
        let ask = s.load == Load::Ready && s.next.is_some() && !s.more && !s.more_failed && s.scroll.pos(PAGE) + view_h + st::MORE_ROWS * row_h >= above + lines_h + under;
        let more_row = s.more || ask;
        let content_h = above + lines_h + if more_row { row_h } else { 0.0 } + end_h + under;
        // `End`: the last loaded row, not the row of skeletons under it.
        let end = content_h - if more_row { row_h } else { 0.0 } - view_h;
        if on_home && shelves > 0 {
            let mut stops = tops.clone();
            stops.extend([lines_h, lines_h + row_h]);
            s.scroll.set_lines(row_h, sh.height, stops, end, now);
        } else if on_home {
            s.scroll.set_rows(row_h, end, now);
        }
        s.scroll.place(PAGE, body, content_h, now);
        for k in page_keys {
            let (old, at) = s.scroll.page_key(PAGE, k, end, now);
            let items: Vec<(f32, f32)> = lines.iter().zip(&tops).map(|(l, top)| (above + top, height(l) - gap)).collect();
            let (line, col) = line_of(&lines, s.focus, s.shelf_focus);
            if let Some(r) = k.focus(&items, above + tops.get(line).copied().unwrap_or(0.0) - old, at, view_h) {
                match lines[r] {
                    Line::Cards { start, len } => (s.focus, s.shelf_focus) = (start + col.min(len - 1), None),
                    Line::Shelf(i) => s.shelf_focus = Some((i, col.min(s.shelves[i].shown.len() - 1))),
                }
            }
        }
        if s.reveal {
            s.reveal = false;
            let (line, _) = line_of(&lines, s.focus, s.shelf_focus);
            if let Some(&top) = tops.get(line) {
                // The last row comes into view with the line under it.
                let bottom = above + top + height(&lines[line]) - gap + if line + 1 == lines.len() { end_h } else { 0.0 };
                s.scroll.reveal(PAGE, top, bottom, now);
            }
        }
        // The animated position: the cards, and the end of the page below (REQ-YT-112 (a)).
        let (scroll, target, focus, on_shelf) = (s.scroll.pos(PAGE), s.scroll.target(PAGE), s.focus, s.shelf_focus);
        let no_click = s.scroll.no_click();
        s.scroll.end_pane(PAGE, ctx, now);
        let mut clicked = None;
        let mut short_clicked = None;
        let mut shelf_turn = None;
        let mut to_channel = None;
        self.thumbs.clear();
        self.short_thumbs.clear();
        self.shelf_arrows.clear();
        for (line, top) in lines.iter().zip(&tops) {
            let y = body.top() - scroll + above + top;
            // With the lines of a shelf, in the space over and under it.
            if y + height(line) <= body.top() || y - gap >= body.bottom() {
                continue;
            }
            let (start, len) = match *line {
                Line::Cards { start, len } => (start, len),
                Line::Shelf(k) => {
                    let shelf = &s.shelves[k];
                    let x0 = main.left() + hm.pad;
                    for line_y in [y - gap / 2.0, y + sh.height + gap / 2.0] {
                        bp.hline(x0..=x0 + shelf_w, line_y, Stroke::new(1.0, st::NAV_SELECTED));
                    }
                    bp.text(Pos2::new(x0, y + shorts::HEAD_H / 2.0), Align2::LEFT_CENTER, &shelf.shelf.title, home::bold(ctx, shorts::FONT_HEAD), Color32::WHITE);
                    // The page arrows, only when there is more than one page (REQ-YT-202 (a)).
                    if shelf.pages() > 1 {
                        for (next, r) in [false, true].into_iter().zip(shorts::arrows(x0 + shelf_w, y)) {
                            let to = if next { shelf.page + 1 } else { shelf.page.wrapping_sub(1) };
                            let enabled = to < shelf.pages();
                            let color = if enabled { Color32::WHITE } else { st::TEXT_DIM };
                            bp.text(r.center(), Align2::CENTER_CENTER, if next { ">" } else { "<" }, home::bold(ctx, shorts::FONT_HEAD), color);
                            if enabled {
                                self.shelf_arrows.push(((k, next), r));
                                let resp = ui.interact(r.intersect(body), egui::Id::unique(("yt-shelf-page", k, next)), Sense::click());
                                if resp.hovered() {
                                    bp.rect_stroke(r, st::RADIUS, Stroke::new(1.0, st::TEXT_DIM), StrokeKind::Inside);
                                }
                                if resp.clicked() && !no_click {
                                    shelf_turn = Some((k, to));
                                }
                            }
                        }
                    }
                    for (i, short) in shelf.shown.iter().enumerate() {
                        let c = &short.card;
                        let x = x0 + i as f32 * (sh.card_w + shorts::GAP);
                        let thumb = Rect::from_min_size(Pos2::new(x, y + shorts::HEAD_H), Vec2::new(sh.card_w, sh.thumb_h));
                        let hit = Rect::from_min_size(thumb.min, Vec2::new(sh.card_w, sh.thumb_h + shorts::TEXT_H));
                        let (title, dim) = card_colors(c, st::TEXT_DIM);
                        shorts::picture(&bp, thumb, tex(ctx, &format!("short:{}", c.video_id), &c.thumbnail));
                        shade(&bp, c, thumb, st::RADIUS);
                        if !short.badge.is_empty() {
                            shorts::badge(&bp, thumb, &short.badge);
                        }
                        let ty = thumb.bottom() + shorts::TEXT_TOP;
                        let h = paint_text(ui, &bp, Pos2::new(x, ty), &c.title, st::FONT_TITLE, title, sh.card_w, 2);
                        stats_line(&bp, Pos2::new(x, ty + h.max(st::TITLE_LINE_H) + shorts::META_TOP), c, FontId::proportional(st::FONT_META), dim, sh.card_w);
                        self.short_thumbs.push(((k, i), thumb));
                        let vis = hit.intersect(body);
                        if vis.is_positive() {
                            let resp = ui.interact(vis, egui::Id::unique(("yt-short", k, i)), Sense::click());
                            if resp.hovered() {
                                bp.rect_stroke(thumb, st::RADIUS, Stroke::new(1.0, st::TEXT_DIM), StrokeKind::Inside);
                            }
                            if resp.clicked() && !no_click {
                                short_clicked = Some((k, i));
                            }
                        }
                        if ring && on_shelf == Some((k, i)) {
                            browse_home::focus_ring(&bp, thumb, st::RADIUS);
                        }
                    }
                    continue;
                }
            };
            for col in 0..len {
                let i = start + col;
                let x = main.left() + if on_home { hm.pad + col as f32 * (hm.card_w + hm.col_gap) } else { st::PAD + col as f32 * (mt.card_w + st::GAP) };
                let hit;
                let thumb;
                // The channel name of the card: its place and the widest width.
                let mut name = None;
                let name_font = if on_home { home::FONT_META } else { st::FONT_META };
                if search {
                    let c = &s.cards[i];
                    let (title, dim) = card_colors(c, st::TEXT_DIM);
                    thumb = Rect::from_min_size(Pos2::new(x, y), Vec2::new(st::SEARCH_THUMB_W, (st::SEARCH_THUMB_W * 9.0 / 16.0).round()));
                    hit = Rect::from_min_size(Pos2::new(x, y), Vec2::new((main.width() - 2.0 * st::PAD).max(0.0), thumb.height()));
                    picture(&bp, thumb, tex(ctx, &c.video_id, &c.thumbnail));
                    if c.length_secs > 0 {
                        badge(&bp, thumb, &length_text(c.length_secs));
                    }
                    progress_bar(&bp, thumb, self.positions.progress(&c.video_id, c.served()));
                    shade(&bp, c, thumb, st::RADIUS);
                    let (tx, tw) = (thumb.right() + st::SEARCH_GAP, (hit.right() - thumb.right() - st::SEARCH_GAP).max(40.0));
                    let mut ty = y + 2.0;
                    ty += paint_text(ui, &bp, Pos2::new(tx, ty), &c.title, st::FONT_TITLE + 2.0, title, tw, 2) + 4.0;
                    if c.members_only {
                        ty += paint_text(ui, &bp, Pos2::new(tx, ty), MEMBERS_LABEL, st::FONT_META, st::MEMBERS_LABEL, tw, 1) + 2.0;
                    }
                    let meta = [Some(c.channel.clone()).filter(|c| !c.is_empty()), stats_text(c)].into_iter().flatten().collect::<Vec<_>>().join(" · ");
                    if !meta.is_empty() {
                        name = Some((Pos2::new(tx, ty), tw));
                        ty += paint_text(ui, &bp, Pos2::new(tx, ty), &meta, st::FONT_META, dim, tw, 1) + 6.0;
                    }
                    if let Some(sum) = &c.summary {
                        paint_text(ui, &bp, Pos2::new(tx, ty), sum, st::FONT_META, dim, tw, 2);
                    }
                } else if lists {
                    let l = &s.lists[i];
                    thumb = Rect::from_min_size(Pos2::new(x, y), Vec2::new(mt.card_w, mt.thumb_h));
                    hit = Rect::from_min_size(Pos2::new(x, y), Vec2::new(mt.card_w, mt.thumb_h + st::TEXT_H - 40.0));
                    picture(&bp, thumb, l.thumbnail.as_ref().and_then(|u| tex(ctx, &format!("pl:{}", l.id), u)));
                    if let Some(n) = l.count {
                        badge(&bp, thumb, &format!("{n} 部影片"));
                    }
                    paint_text(ui, &bp, Pos2::new(x, y + mt.thumb_h + st::TEXT_TOP), &l.title, st::FONT_TITLE, Color32::WHITE, mt.card_w, 2);
                } else if on_home {
                    let c = &s.cards[i];
                    let (title, dim) = card_colors(c, st::NAV_TEXT);
                    thumb = Rect::from_min_size(Pos2::new(x, y), hm.thumb);
                    hit = Rect::from_min_size(Pos2::new(x, y), Vec2::new(hm.card_w, row_h - gap));
                    picture(&bp, thumb, tex(ctx, &c.video_id, &c.thumbnail));
                    if c.length_secs > 0 {
                        badge(&bp, thumb, &length_text(c.length_secs));
                    }
                    progress_bar(&bp, thumb, self.positions.progress(&c.video_id, c.served()));
                    shade(&bp, c, thumb, st::RADIUS);
                    let mut tx = thumb.right() + hm.text_gap;
                    if let Some(url) = &c.avatar {
                        let at = Pos2::new(tx, y + home::TEXT_TOP);
                        home::avatar(&bp, at, tex(ctx, &format!("avatar {url}"), url));
                        shade(&bp, c, Rect::from_min_size(at, Vec2::splat(home::AVATAR)), home::AVATAR / 2.0);
                        tx += home::AVATAR + home::AVATAR_GAP;
                    }
                    let tw = (hit.right() - tx).max(40.0);
                    let mut ty = y + home::TEXT_TOP;
                    ty += home::title(ui, &bp, Pos2::new(tx, ty), &c.title, title, tw) + home::TITLE_GAP;
                    // The text in the middle of its line.
                    let font = FontId::proportional(home::FONT_META);
                    let lead = (home::META_LINE_H - ui.fonts_mut(|f| f.row_height(&font))) / 2.0;
                    if !c.channel.is_empty() {
                        let at = Pos2::new(tx, ty + lead);
                        name = Some((at, tw));
                        paint_text(ui, &bp, at, &c.channel, home::FONT_META, dim, tw, 1);
                        ty += home::META_LINE_H;
                    }
                    stats_line(&bp, Pos2::new(tx, ty + lead), c, font, dim, tw);
                } else {
                    let c = &s.cards[i];
                    let (title, dim) = card_colors(c, st::TEXT_DIM);
                    thumb = Rect::from_min_size(Pos2::new(x, y), Vec2::new(mt.card_w, mt.thumb_h));
                    hit = Rect::from_min_size(Pos2::new(x, y), Vec2::new(mt.card_w, mt.thumb_h + st::TEXT_H - 8.0));
                    picture(&bp, thumb, tex(ctx, &c.video_id, &c.thumbnail));
                    if c.length_secs > 0 {
                        badge(&bp, thumb, &length_text(c.length_secs));
                    }
                    progress_bar(&bp, thumb, self.positions.progress(&c.video_id, c.served()));
                    shade(&bp, c, thumb, st::RADIUS);
                    let mut ty = y + mt.thumb_h + st::TEXT_TOP;
                    let h = paint_text(ui, &bp, Pos2::new(x, ty), &c.title, st::FONT_TITLE, title, mt.card_w, 2);
                    ty += h.max(st::TITLE_LINE_H) + 3.0;
                    if !c.channel.is_empty() {
                        name = Some((Pos2::new(x, ty), mt.card_w));
                        paint_text(ui, &bp, Pos2::new(x, ty), &c.channel, st::FONT_META, dim, mt.card_w, 1);
                        ty += st::META_LINE_H;
                    }
                    stats_line(&bp, Pos2::new(x, ty), c, FontId::proportional(st::FONT_META), dim, mt.card_w);
                }
                self.thumbs.push((i, thumb));
                let vis = hit.intersect(body);
                if vis.is_positive() {
                    let resp = ui.interact(vis, egui::Id::unique(("yt-item", cur.name(), i)), Sense::click());
                    if resp.hovered() {
                        bp.rect_stroke(thumb, st::RADIUS, Stroke::new(1.0, st::TEXT_DIM), StrokeKind::Inside);
                    }
                    if resp.clicked() && !no_click {
                        clicked = Some(i);
                    }
                }
                if let Some((at, w)) = name
                    && let Some((id, c)) = s.cards.get(i).and_then(|c| Some((c.channel_id.as_ref()?, &c.channel)))
                    && !c.is_empty()
                    && name_link(ui, &bp, body, at, c, FontId::proportional(name_font), w, egui::Id::unique(("yt-card-channel", cur.name(), i)))
                    && !no_click
                {
                    to_channel = Some((i, id.clone(), c.clone()));
                }
                if ring && on_shelf.is_none() && i == focus {
                    browse_home::focus_ring(&bp, thumb, st::RADIUS);
                }
            }
        }
        if more_row {
            let c = Self::skeleton_color(ctx);
            let y = body.top() - scroll + above + lines_h;
            for col in 0..cols {
                if search {
                    skel::row(&bp, main.left() + st::PAD, y, main.width(), c);
                } else if on_home {
                    skel::home_card(&bp, main.left() + hm.pad + col as f32 * (hm.card_w + hm.col_gap), y, &hm, c);
                } else {
                    skel::card(&bp, main.left() + st::PAD + col as f32 * (mt.card_w + st::GAP), y, &mt, c);
                }
            }
        }
        if end_h > 0.0 {
            let y = body.top() - scroll + above + lines_h + under.min(0.0) + end_h / 2.0;
            bp.text(Pos2::new(body.center().x, y), Align2::CENTER_CENTER, END_OF_LIST, FontId::proportional(st::FONT_HINT), st::TEXT_DIM);
        }
        let pic = if search {
            Vec2::new(st::SEARCH_THUMB_W, search_row_h())
        } else if on_home {
            hm.thumb
        } else {
            Vec2::new(mt.card_w, mt.thumb_h)
        };
        self.layout_line = Some(format!("[ui] layout youtube page={} items={} cols={} card={:.0}x{:.0} focus={} scroll={:.0}{}{}", cur.name(), n, cols, pic.x, pic.y, focus, target, if more_row { " skeleton_row=1" } else { "" }, if end_h > 0.0 { " end=1" } else { "" }));
        if shelves > 0
            && let Some(l) = self.layout_line.as_mut()
        {
            l.push_str(&format!(" shelves={shelves} short={:.0}x{:.0}", sh.card_w, sh.thumb_h));
            if let Some((k, i)) = on_shelf {
                l.push_str(&format!(" shelf_focus={k},{i}"));
            }
        }
        if let Some((k, page)) = shelf_turn
            && let Some(s) = self.secs.get_mut(&cur)
        {
            s.shelves[k].turn(page);
        }
        if ask {
            self.request(cur.clone(), true);
        }
        if let Some((i, id, name)) = to_channel {
            self.keyed = false;
            self.zone = Zone::Grid;
            if let Some(s) = self.secs.get_mut(&cur) {
                (s.focus, s.shelf_focus) = (i, None);
            }
            self.open_channel(id, name, "card");
        } else if let Some(i) = clicked {
            self.keyed = false;
            self.editing = false;
            self.zone = Zone::Grid;
            if let Some(s) = self.secs.get_mut(&cur) {
                (s.focus, s.shelf_focus) = (i, None);
            }
            self.activate(i);
        } else if let Some((k, i)) = short_clicked {
            self.keyed = false;
            self.editing = false;
            self.zone = Zone::Grid;
            if let Some(s) = self.secs.get_mut(&cur) {
                s.shelf_focus = Some((k, i));
            }
            self.activate_short(k, i);
        }
    }

    /// The chips of the home in `area` of the left list, under a line (REQ-YT-181,
    /// `docs/design/Y-HOME-STYLE.md`), and their clicks. They scroll up and down on their own.
    fn draw_chips(&mut self, ui: &mut egui::Ui, area: Rect, now: Instant) {
        let ring = self.zone == Zone::Chips && self.cur_focus_visible();
        let Some(s) = self.secs.get_mut(&self.cur) else { return };
        ui.painter_at(area).hline(area.left() + st::NAV_PAD..=area.right() - st::NAV_PAD, area.top() + 0.5, Stroke::new(1.0, st::NAV_SELECTED));
        let view = Rect::from_min_max(Pos2::new(area.left(), area.top() + 1.0), area.max);
        let p = ui.painter_at(view);
        let top = |i: usize| home::CHIPS_GAP + i as f32 * home::CHIP_H;
        s.scroll.place(CHIPS, view, top(s.chips.len()) + home::CHIPS_GAP, now);
        if std::mem::take(&mut s.chip_reveal) {
            // The first one comes with the space above it.
            let at = top(s.chip_focus);
            s.scroll.reveal(CHIPS, at - home::CHIPS_GAP, at + home::CHIP_H, now);
        }
        let (pos, no_click) = (s.scroll.pos(CHIPS), s.scroll.no_click());
        let mut picked = None;
        for (i, c) in s.chips.iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(view.left() + st::NAV_PAD, view.top() + top(i) - pos), Vec2::new(view.width() - 2.0 * st::NAV_PAD, home::CHIP_H));
            let vis = r.intersect(view);
            if !vis.is_positive() {
                continue;
            }
            let resp = ui.interact(vis, egui::Id::unique(("yt-chip", i)), Sense::click());
            let color = if i == s.chip { st::CHIP_SELECTED_TEXT } else { st::NAV_TEXT };
            if i == s.chip {
                p.rect_filled(r, st::NAV_RADIUS, st::CHIP_SELECTED);
            } else if resp.hovered() {
                p.rect_filled(r, st::NAV_RADIUS, st::NAV_HOVER);
            }
            let lead = (home::CHIP_H - ui.fonts_mut(|f| f.row_height(&FontId::proportional(home::FONT_CHIP)))) / 2.0;
            paint_text(ui, &p, r.min + Vec2::new(home::CHIP_PAD, lead), &c.text, home::FONT_CHIP, color, r.width() - 2.0 * home::CHIP_PAD, 1);
            if ring && i == s.chip_focus {
                browse_home::focus_ring(&p, r, st::NAV_RADIUS);
            }
            if resp.clicked() && !no_click {
                picked = Some(i);
            }
        }
        s.scroll.end_pane(CHIPS, ui.ctx(), now);
        if let Some(i) = picked {
            self.keyed = false;
            self.zone = Zone::Chips;
            if let Some(s) = self.secs.get_mut(&self.cur) {
                s.chip_focus = i;
            }
            self.pick_chip(i);
        }
    }

    /// The rectangle of the search field in the heading line of the main area `main`.
    pub(crate) fn field_rect(main: Rect) -> Rect {
        let w = (main.width() - 2.0 * st::PAD).clamp(80.0, st::SEARCH_MAX_W);
        Rect::from_min_size(Pos2::new(main.left() + st::PAD, main.top() + (st::HEAD_H - st::SEARCH_H) / 2.0), Vec2::new(w, st::SEARCH_H))
    }

    /// The search field in the heading line of the search page.
    fn draw_field(&mut self, ui: &mut egui::Ui, main: Rect) {
        let r = Self::field_rect(main);
        let w = r.width();
        ui.painter().rect_filled(r, st::NAV_RADIUS, st::SEARCH_BG);
        if self.editing {
            ui.painter().rect_stroke(r, st::NAV_RADIUS, Stroke::new(1.0, st::NAV_TEXT), StrokeKind::Inside);
        }
        let edit = egui::TextEdit::singleline(&mut self.query)
            .hint_text("搜尋 YouTube")
            .font(FontId::proportional(st::FONT_SEARCH))
            .char_limit(200)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::symmetric(14, 9))
            .align(Align2::LEFT_CENTER)
            .desired_width(w);
        let resp = ui.put(r, edit);
        if resp.clicked() {
            self.editing = true;
        }
        if self.editing && !resp.has_focus() {
            resp.request_focus();
        } else if !self.editing && resp.has_focus() {
            resp.surrender_focus();
        }
        // A press outside the field ends the typing.
        let outside = ui.ctx().input(|i| i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|p| !r.contains(p)));
        if outside {
            self.editing = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixtures() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/browse")
    }

    /// The fake with a list of the calls it got.
    struct Spy {
        inner: FakeYt,
        calls: Mutex<Vec<String>>,
        prewarms: std::sync::atomic::AtomicUsize,
    }

    impl Spy {
        fn new(state: Option<&str>) -> Arc<Spy> {
            Arc::new(Spy { inner: FakeYt::load(&fixtures()).expect("fixture has the YouTube fake").with_state(state), calls: Mutex::new(Vec::new()), prewarms: Default::default() })
        }
        fn calls(&self) -> Vec<String> {
            self.calls.lock().unwrap().clone()
        }
        fn note(&self, s: impl Into<String>) {
            self.calls.lock().unwrap().push(s.into());
        }
    }

    impl YtSource for Spy {
        fn start_prewarm(&self) {
            self.prewarms.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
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
        fn chip(&self, token: &str) -> Res<Page> {
            self.note(format!("chip:{token}"));
            self.inner.chip(token)
        }
        fn watch(&self, id: &str) -> Res<WatchData> {
            self.watch_in(id, None)
        }
        fn watch_in(&self, id: &str, playlist: Option<&str>) -> Res<WatchData> {
            self.note(format!("watch:{id}:{}", playlist.unwrap_or("-")));
            self.inner.watch_in(id, playlist)
        }
        fn comments(&self, token: &str) -> Res<CommentsData> {
            self.note(format!("comments:{token}"));
            self.inner.comments(token)
        }
    }

    fn fake_card(id: &str) -> YtCard {
        YtCard { video_id: id.into(), title: id.into(), channel: String::new(), channel_id: None, length_secs: 0, thumbnail: String::new(), views: None, published: None, summary: None, resume_secs: None, progress_pct: None, avatar: None, members_only: false }
    }

    fn yt(state: Option<&str>) -> (Yt, Arc<Spy>) {
        let spy = Spy::new(state);
        let mut y = Yt::new(spy.clone(), Arc::new(|| {})).sync();
        y.enter();
        y.poll();
        (y, spy)
    }

    fn ids(y: &Yt, sec: &Sec) -> Vec<String> {
        y.cards_of(sec).iter().map(|c| c.video_id.clone()).collect()
    }

    /// TD-YT-YTBG-PREWARM: the helper is started by `Yt::new`, before the tab is opened.
    #[test]
    fn the_helper_is_started_once_before_the_tab_is_opened() {
        let spy = Spy::new(None);
        let y = Yt::new(spy.clone(), Arc::new(|| {}));
        assert_eq!(spy.prewarms.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(spy.calls(), Vec::<String>::new(), "no page was asked for");
        assert!(y.status().is_none());
    }

    #[test]
    fn home_cards_keep_the_order_and_the_fields() {
        let (y, spy) = yt(None);
        assert_eq!(spy.calls(), ["home"]);
        assert_eq!(y.load_of(&Sec::Home), Some(Load::Ready));
        // 12 cards; the one without a thumbnail is dropped, the order is the file's.
        let want: Vec<String> = (1..=12).map(|n| format!("vid-{n:03}")).collect();
        assert_eq!(ids(&y, &Sec::Home), want);
        let c = &y.cards_of(&Sec::Home)[0];
        assert_eq!((c.title.as_str(), c.channel.as_str(), c.length_secs > 0), ("三十分鐘做完的夜市小吃", "夜市料理研究室", true));
        let t = Path::new(&c.thumbnail);
        assert!(t.is_absolute() && t.ends_with(Path::new("backdrops").join("b1.png")), "a file of the directory");
    }

    /// REQ-YT-062: views and age follow the answer; a card without them shows neither.
    #[test]
    fn views_and_age_only_when_the_answer_has_them() {
        let (y, _) = yt(None);
        let cards = y.cards_of(&Sec::Home);
        assert_eq!(stats_text(&cards[0]).as_deref(), Some("90 萬次觀看 · 2 天前"));
        // Every 4th card has none (`n % 4 == 3`).
        let bare = cards.iter().find(|c| c.video_id == "vid-003").unwrap();
        assert_eq!((bare.views.clone(), bare.published.clone(), stats_text(bare)), (None, None, None));
        let only_age = YtCard { published: Some("昨天".into()), ..bare.clone() };
        assert_eq!(stats_text(&only_age).as_deref(), Some("昨天"));
        assert_eq!(stats_text(&YtCard { views: Some("1 次觀看".into()), ..bare.clone() }).as_deref(), Some("1 次觀看"));
    }

    #[test]
    fn length_text_forms() {
        assert_eq!([length_text(7), length_text(187), length_text(3723), length_text(36000)], ["0:07", "3:07", "1:02:03", "10:00:00"]);
    }

    /// REQ-YT-062: the next page is asked for with the token, and only when there is one.
    #[test]
    fn next_page_needs_a_token() {
        let (mut y, spy) = yt(None);
        y.request(Sec::Home, true);
        y.poll();
        assert_eq!(spy.calls(), ["home", "more:home2"]);
        assert_eq!(ids(&y, &Sec::Home).len(), 20);
        assert_eq!(ids(&y, &Sec::Home)[12], "vid-013", "the new cards come after the first page");
        // The last page has no token: no request.
        y.request(Sec::Home, true);
        y.poll();
        assert_eq!(spy.calls(), ["home", "more:home2"]);
        // Same for a page that was never loaded.
        y.request(Sec::Subs, true);
        assert_eq!(spy.calls().len(), 2);
    }

    #[test]
    fn a_failed_next_page_keeps_the_cards_and_waits_for_f5() {
        struct Flaky(FakeYt);
        impl YtSource for Flaky {
            fn home(&self) -> Res<Page> {
                self.0.home()
            }
            fn subscriptions(&self) -> Res<Page> {
                self.0.subscriptions()
            }
            fn playlists(&self) -> Res<Vec<YtPlaylist>> {
                self.0.playlists()
            }
            fn playlist(&self, id: &str) -> Res<Page> {
                self.0.playlist(id)
            }
            fn search(&self, t: &str) -> Res<Page> {
                self.0.search(t)
            }
            fn more(&self, _: &Continuation) -> Res<Page> {
                Err(Error::Network)
            }
        }
        let mut y = Yt::new(Arc::new(Flaky(FakeYt::load(&fixtures()).unwrap())), Arc::new(|| {})).sync();
        y.enter();
        y.poll();
        y.request(Sec::Home, true);
        y.poll();
        assert_eq!((y.load_of(&Sec::Home), y.cards_of(&Sec::Home).len()), (Some(Load::Ready), 12));
        assert!(y.secs[&Sec::Home].more_failed && !y.secs[&Sec::Home].more);
    }

    /// REQ-YT-061 and 064: the three items, each with its own request.
    #[test]
    fn the_three_pages_and_a_playlist() {
        let (mut y, spy) = yt(None);
        y.pick_nav(1);
        y.poll();
        assert_eq!((y.cur.clone(), y.heading()), (Sec::Subs, "訂閱的最新影片".to_string()));
        assert_eq!(y.cards_of(&Sec::Subs).len(), 10);
        y.pick_nav(2);
        y.poll();
        let lists = y.lists_of(&Sec::Playlists);
        assert_eq!(lists.iter().map(|l| (l.title.as_str(), l.count)).collect::<Vec<_>>(), [("週末單車路線", Some(8)), ("夜市料理", Some(5)), ("稍後再看的長片單：從山城到海邊的所有記錄", Some(24)), ("Quiet Lab", Some(3))]);
        assert!(lists[2].thumbnail.is_none() && lists[0].thumbnail.is_some());
        // A pick opens the playlist: one `browse` request, the cards of the file (8, without the 3
        // members-only ones).
        y.activate(0);
        y.poll();
        assert_eq!(y.cur, Sec::Playlist("PLfake1".into()));
        assert_eq!((y.heading(), y.cards_of(&y.cur.clone()).len(), y.nav_index()), ("週末單車路線".to_string(), 5, Some(2)));
        assert_eq!(spy.calls(), ["home", "subscriptions", "playlists", "playlist:PLfake1"]);
        // Esc goes back to the list; it is not asked for again.
        y.key(Key::Esc);
        assert_eq!(y.cur, Sec::Playlists);
        assert_eq!(spy.calls().len(), 4);
        // A page seen before is shown again without a request.
        y.pick_nav(0);
        assert_eq!(spy.calls().len(), 4);
    }

    /// DEF-YT-SEARCH-HIDDEN: the search field has a rectangle in the window, with a width and a
    /// height, from the narrowest window to a wide one.
    #[test]
    fn search_field_is_inside_the_window() {
        for (w, h) in [(720.0, 480.0), (1280.0, 720.0), (1920.0, 1080.0)] {
            let window = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h));
            let area = Rect::from_min_max(Pos2::new(0.0, 80.0), window.max);
            let main = Rect::from_min_max(Pos2::new(area.left() + st::NAV_W, area.top()), area.max);
            let r = Yt::field_rect(main);
            assert!(r.width() > 0.0 && r.height() > 0.0, "{w}x{h}: {r:?}");
            assert!(window.contains_rect(r), "{w}x{h}: {r:?}");
        }
    }

    /// DEF-YT-SEARCH-HIDDEN: an input method (fcitx5) commits the text as `Ime::Commit`, not as
    /// `Text`; the field takes it, so `Enter` sends the term.
    #[test]
    fn search_field_takes_an_ime_commit() {
        use egui::{Event, ImeEvent, RawInput};
        let (mut y, spy) = yt(None);
        y.open_search();
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
        let main = Rect::from_min_max(Pos2::new(220.0, 80.0), screen.max);
        let ctx = egui::Context::default();
        let frame = |y: &mut Yt, events: Vec<Event>| {
            let mut out = ctx.run_ui(RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| y.draw_field(ui, main));
            out.textures_delta.clear();
        };
        // The first frames give the field the focus.
        frame(&mut y, vec![]);
        frame(&mut y, vec![]);
        frame(&mut y, vec![Event::Ime(ImeEvent::Preedit { text: "ce".into(), active_range_chars: None })]);
        frame(&mut y, vec![Event::Ime(ImeEvent::Commit("測試".into()))]);
        assert_eq!(y.query, "測試");
        y.submit();
        assert_eq!(spy.calls().last().map(String::as_str), Some("search"));
    }

    /// DEF-YT-SEARCH-IME: without an input method the keys come as `Text` events; they enter the
    /// field too, then `Enter` sends the term.
    #[test]
    fn search_field_takes_text_events() {
        use egui::{Event, RawInput};
        let (mut y, spy) = yt(None);
        y.open_search();
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
        let main = Rect::from_min_max(Pos2::new(220.0, 80.0), screen.max);
        let ctx = egui::Context::default();
        for events in [vec![], vec![], vec![Event::Text("a".into())], vec![Event::Text("b".into())]] {
            let mut out = ctx.run_ui(RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| y.draw_field(ui, main));
            out.textures_delta.clear();
        }
        assert_eq!(y.query, "ab");
        y.submit();
        assert_eq!(spy.calls().last().map(String::as_str), Some("search"));
    }

    /// Open the playlist `PLfake4` (3 videos) at card `i`, and let the watch page answer.
    fn open_fake4(i: usize) -> (Yt, Arc<Spy>) {
        open_playlist("PLfake4", i)
    }

    fn open_playlist(id: &str, i: usize) -> (Yt, Arc<Spy>) {
        let (mut y, spy) = yt(None);
        y.show(Sec::Playlist(id.into()));
        y.poll();
        y.open_page(i);
        y.poll();
        y.watch.as_mut().unwrap().poll();
        (y, spy)
    }

    /// The end of a play (`Yt::autoplay_next`), then the page answers: the video that the page
    /// asks to play, and whether it went on.
    fn end_of_play(y: &mut Yt) -> Option<String> {
        let can = y.can_autoplay();
        assert_eq!(y.autoplay_next(), can);
        if !can {
            return None;
        }
        let w = y.watch.as_mut().unwrap();
        let id = w.take_play().map(|(id, start)| {
            assert_eq!(start, 0);
            id
        });
        w.poll();
        id
    }

    /// REQ-YT-092 (1): from the first video, the next two follow one after the other, at once
    /// and with no count down; the end of the third stops on its watch page.
    #[test]
    fn a_playlist_goes_on_to_the_next_video_until_the_last() {
        let (mut y, spy) = open_fake4(0);
        assert_eq!(spy.calls().last().unwrap(), "watch:vid-090:PLfake4");
        assert_eq!(end_of_play(&mut y).as_deref(), Some("vid-091"));
        assert_eq!(end_of_play(&mut y).as_deref(), Some("vid-092"));
        assert_eq!(y.opened.as_deref(), Some("vid-092"));
        assert_eq!(&spy.calls()[spy.calls().len() - 2..], ["watch:vid-091:PLfake4", "watch:vid-092:PLfake4"]);
        // The last video ended: no new play, no new request, the watch page stays.
        let n = spy.calls().len();
        assert_eq!(end_of_play(&mut y), None);
        assert_eq!(spy.calls().len(), n);
        assert_eq!(y.watch.as_ref().unwrap().card.video_id, "vid-092");
    }

    /// REQ-YT-161 (1) to (4): the width of the bar on a card picture, within 1 px.
    #[test]
    fn progress_bar_width() {
        let thumb = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(320.0, 180.0));
        for (share, want) in [(Some(0.25), Some(80.0)), (Some(0.1), Some(32.0)), (Some(1.0), Some(320.0)), (Some(0.0), None), (None, None)] {
            let ctx = egui::Context::default();
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))), ..Default::default() };
            let mut out = ctx.run_ui(raw, |ui| progress_bar(ui.painter(), thumb, share));
            out.textures_delta.clear();
            let done = out.shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Rect(r) if r.fill == st::PROGRESS_DONE => Some(r.rect),
                _ => None,
            });
            assert_eq!(done.is_some(), want.is_some(), "{share:?}");
            if let (Some(r), Some(w)) = (done, want) {
                assert!((r.width() - w).abs() < 1.0 && r.left() == thumb.left() && r.bottom() == thumb.bottom(), "{r}");
            }
        }
    }

    /// REQ-YT-067: the chapters of the video that plays, after its page was left too. Empty for
    /// another video, and until the answer comes.
    #[test]
    fn chapters_of_the_video_that_plays() {
        let (mut y, _) = open_fake4(0);
        let ch = vec![crate::youtube_catalog::Chapter { title: "開場".into(), start_secs: 0, thumbnail: None }];
        let w = y.watch.as_mut().unwrap();
        w.play_now();
        let mut data = w.data.take().unwrap();
        assert_eq!(y.take_play().unwrap().0, "vid-090");
        assert!(y.playing_chapters("vid-090").is_empty(), "no answer yet");
        data.chapters = ch.clone();
        y.watch.as_mut().unwrap().data = Some(data);
        assert_eq!(y.playing_chapters("vid-090"), ch);
        y.leave();
        assert_eq!(y.playing_chapters("vid-090"), ch);
        assert!(y.playing_chapters("vid-091").is_empty());
        y.play_over();
        assert!(y.playing_chapters("vid-090").is_empty());
    }

    /// REQ-YT-144, 145: the first video of a playlist plays, the user leaves its page and opens the
    /// page of another video. The playlist goes on (its end, and `Shift`+`N`), the page shown
    /// stays, and the position goes to the video that played. After the play: the page shown.
    #[test]
    fn a_playlist_goes_on_when_its_page_was_left() {
        for step in [false, true] {
            let (mut y, spy) = open_fake4(0);
            y.watch.as_mut().unwrap().play_now();
            assert_eq!(y.take_play(), Some(("vid-090".into(), 0)));
            y.leave();
            assert!(y.watch.is_none() && y.can_autoplay());
            y.show(Sec::Home);
            y.poll();
            y.open_page(0);
            y.poll();
            let shown = y.watch.as_ref().unwrap().card.video_id.clone();
            y.stopped("vid-090", 33.0, None);
            assert_eq!((y.watch.as_ref().unwrap().pos, y.kept.as_ref().unwrap().pos), (0.0, 33.0));
            for want in ["vid-091", "vid-092"] {
                assert!(if step { y.step_video(true) } else { y.autoplay_next() }, "{want}");
                assert_eq!(y.take_play(), Some((want.to_string(), 0)));
                y.poll();
            }
            assert!(!y.can_autoplay() && !y.can_step(true) && y.can_step(false));
            assert_eq!(y.watch.as_ref().unwrap().card.video_id, shown);
            assert!(!spy.calls().iter().any(|c| c.starts_with("comments")));
            // Played from the page shown: that one counts from now on.
            y.watch.as_mut().unwrap().play_now();
            assert_eq!(y.take_play().map(|p| p.0), Some(shown));
            assert!(y.kept.is_none() && !y.can_step(false));
            y.leave();
            assert!(y.kept.is_some());
            y.play_over();
            assert!(y.kept.is_none() && !y.can_step(true));
        }
    }

    /// REQ-YT-193 (b): the end of a play and `Shift`+`N`, `Shift`+`P` go past the members-only
    /// videos of a playlist: no play and no request for them. Only such videos left: the end.
    #[test]
    fn a_playlist_goes_past_the_members_only_videos() {
        let (mut y, spy) = open_playlist("PLfake1", 0);
        for want in ["vid-053", "vid-054", "vid-055", "vid-056"] {
            assert_eq!(end_of_play(&mut y).as_deref(), Some(want));
        }
        let n = spy.calls().len();
        assert!(!y.can_step(true) && !y.step_video(true) && !y.wants_play());
        assert_eq!(end_of_play(&mut y), None);
        assert_eq!(spy.calls().len(), n);

        let (mut y, step_spy) = open_playlist("PLfake1", 0);
        for (next, want) in [(true, "vid-053"), (false, "vid-050")] {
            assert!(y.can_step(next) && y.step_video(next));
            assert_eq!(y.take_play(), Some((want.to_string(), 0)));
            y.watch.as_mut().unwrap().poll();
        }
        for c in spy.calls().iter().chain(&step_spy.calls()) {
            assert!(!["vid-051", "vid-052", "vid-057"].iter().any(|m| c.contains(m)), "{c}");
        }
    }

    /// REQ-YT-092 (3): from the second video (`currentIndex` 1) the third follows.
    #[test]
    fn a_playlist_started_at_the_second_video_plays_the_third() {
        let (mut y, _) = open_fake4(1);
        assert_eq!(end_of_play(&mut y).as_deref(), Some("vid-092"));
        assert_eq!(end_of_play(&mut y), None);
    }

    /// REQ-YT-092 (4): a video from the home page, a search or the related column does not go on.
    #[test]
    fn a_video_outside_a_playlist_does_not_go_on() {
        let (mut y, spy) = yt(None);
        y.open_page(0);
        y.poll();
        y.watch.as_mut().unwrap().poll();
        assert!(spy.calls().last().unwrap().ends_with(":-"));
        let n = spy.calls().len();
        assert_eq!(end_of_play(&mut y), None);
        assert_eq!(spy.calls().len(), n);
    }

    /// REQ-PLAY-075 (1) to (3): the next and the previous video of a playlist, and outside one
    /// the first related video and no previous one.
    #[test]
    fn video_step_in_and_outside_a_playlist() {
        let step = |y: &mut Yt, next: bool| {
            let can = y.can_step(next);
            assert_eq!(y.step_video(next), can);
            let w = y.watch.as_mut().unwrap();
            w.poll();
            w.take_play().map(|p| p.0)
        };
        let (mut y, _) = open_fake4(1);
        assert_eq!(step(&mut y, true).as_deref(), Some("vid-092"));
        assert_eq!(step(&mut y, true), None, "the last video");
        assert_eq!(step(&mut y, false).as_deref(), Some("vid-091"));
        assert_eq!(step(&mut y, false).as_deref(), Some("vid-090"));
        assert_eq!(step(&mut y, false), None, "the first video");
        assert_eq!(y.watch.as_ref().unwrap().card.video_id, "vid-090");

        let (mut y, _) = yt(None);
        y.open_page(0);
        y.poll();
        y.watch.as_mut().unwrap().poll();
        let first = y.watch.as_ref().unwrap().data.as_ref().unwrap().related[0].video_id.clone();
        assert_eq!(step(&mut y, false), None);
        assert_eq!(step(&mut y, true), Some(first.clone()));
        assert_eq!(y.watch.as_ref().unwrap().card.video_id, first);
    }

    /// REQ-PLAY-078: `/` opens the search, the arrows and `Enter` open the second card, `Esc`
    /// comes back to the home with the focus on it.
    #[test]
    fn browse_keys_open_the_second_card_and_come_back() {
        let (mut y, _) = yt(None);
        let second = y.cards_of(&Sec::Home)[1].video_id.clone();
        y.key(Key::Search);
        assert!(y.editing);
        y.key(Key::Esc);
        assert!(!y.editing && y.cur == Sec::Home);
        y.zone = Zone::Grid;
        y.view = Vec2::new(1280.0, 640.0);
        y.key(Key::Right);
        y.key(Key::Enter);
        assert_eq!(y.take_play().map(|p| p.0), Some(second), "it plays at once");
        assert!(y.watch.is_none() && y.cur == Sec::Home);
        assert_eq!((y.focus_of(&Sec::Home), y.zone), (1, Zone::Grid));
    }

    /// REQ-YT-063: the search of the YouTube pages sends the `search` request and nothing else.
    #[test]
    fn search_asks_youtube_only() {
        let (mut y, spy) = yt(None);
        let before = spy.calls();
        y.open_search();
        assert!(y.editing);
        // An empty term sends nothing.
        y.key(Key::Enter);
        assert_eq!(spy.calls(), before);
        y.query = "單車".into();
        y.key(Key::Enter);
        y.poll();
        assert_eq!(spy.calls()[before.len()..], ["search"]);
        assert!(!y.logs.iter().any(|l| l.contains("單車")), "the term is not logged");
        assert!(y.logs.iter().any(|l| l == "youtube search len=2"));
        let list = ids(&y, &Sec::Search);
        assert_eq!(list.len(), 10);
        assert_eq!((list[0].as_str(), y.cards_of(&Sec::Search)[0].summary.is_some(), y.cards_of(&Sec::Search)[4].summary.is_some()), ("vid-100", true, false));
        // Esc: back to the page before the search.
        y.key(Key::Esc);
        assert_eq!(y.cur, Sec::Home);
    }

    /// REQ-YT-065 (1) to (4) at the page.
    #[test]
    fn states_of_a_page() {
        for (state, want) in [
            ("notlogged", (NOT_LOGGED_IN, LOGIN_HINT)),
            ("notinstalled", ("YouTube 元件沒有安裝", "")),
            ("protocol", (PROTOCOL_CHANGED, RETRY_HINT)),
            ("network", (NETWORK_ERROR, RETRY_HINT)),
            ("empty", (EMPTY_FEED, EMPTY_HINT)),
        ] {
            let (y, _) = yt(Some(state));
            assert_eq!(y.status(), Some(want), "{state}");
        }
        let (y, _) = yt(None);
        assert_eq!(y.status(), None);
        // A page that waits for its reply.
        let spy = Spy::new(None);
        let mut y = Yt::new(spy, Arc::new(|| {})).sync();
        y.enter();
        assert_eq!(y.status(), Some((LOADING, "")));
    }

    /// Draw the pages once in a window `w` x `h`; the pictures are not there (None).
    fn draw_once(y: &mut Yt, ctx: &egui::Context, w: f32, h: f32) -> String {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h));
        let area = Rect::from_min_max(Pos2::new(0.0, 80.0), screen.max);
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| y.draw(ui, area, Instant::now(), &mut |_, _, _| None));
        out.textures_delta.clear();
        y.layout_line.clone().unwrap_or_default()
    }

    /// The playlists page: its own empty text, and no number for a list without a count.
    #[test]
    fn playlists_page_empty_and_without_a_count() {
        let (mut y, _) = yt(Some("empty"));
        y.pick_nav(2);
        y.poll();
        assert_eq!(y.status().map(|s| s.0), Some("沒有播放清單"));
        y.pick_nav(1);
        y.poll();
        assert_eq!(y.status().map(|s| s.0), Some(EMPTY_FEED));

        fn texts(s: &egui::Shape, out: &mut Vec<String>) {
            match s {
                egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
                egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
                _ => {}
            }
        }
        let (mut y, _) = yt(None);
        y.pick_nav(2);
        y.poll();
        y.secs.get_mut(&Sec::Playlists).unwrap().lists[0].count = None;
        let ctx = egui::Context::default();
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| y.draw(ui, screen, Instant::now(), &mut |_, _, _| None));
        out.textures_delta.clear();
        let mut all = Vec::new();
        out.shapes.iter().for_each(|s| texts(&s.shape, &mut all));
        assert!(all.iter().any(|t| t == "週末單車路線"), "{all:?}");
        let counts: Vec<&str> = all.iter().filter(|t| t.ends_with(" 部影片")).map(String::as_str).collect();
        assert_eq!(counts, ["5 部影片", "24 部影片", "3 部影片"]);
    }

    fn skeleton_of(line: &str) -> Option<usize> {
        line.split("skeleton=").nth(1)?.split(' ').next()?.parse().ok()
    }

    /// REQ-YT-101: before the answer the page has skeleton cards for one screen, no 載入中…, no
    /// focus on a skeleton; the answer replaces them.
    #[test]
    fn skeleton_cards_fill_one_screen_until_the_answer() {
        let ctx = egui::Context::default();
        for (name, sizes) in [("home", [(1280.0, 720.0), (1920.0, 1080.0)]), ("subs", [(1280.0, 720.0), (1920.0, 1080.0)]), ("playlists", [(1280.0, 720.0), (1920.0, 1080.0)]), ("search", [(1280.0, 720.0), (1920.0, 1080.0)])] {
            let spy = Spy::new(None);
            let mut y = Yt::new(spy, Arc::new(|| {})).sync();
            y.enter();
            match name {
                "subs" => y.pick_nav(1),
                "playlists" => y.pick_nav(2),
                "search" => {
                    y.query = "x".into();
                    y.submit();
                }
                _ => {}
            }
            let mut counts = Vec::new();
            for (w, h) in sizes {
                let line = draw_once(&mut y, &ctx, w, h);
                let n = skeleton_of(&line).unwrap_or_else(|| panic!("{name} {w}x{h}: no skeleton in {line}"));
                let body_h = h - 80.0 - if name == "home" { 0.0 } else { st::HEAD_H };
                assert_eq!(n, skel::count(&y.cur, w - y.nav_w(), body_h), "{name} {w}x{h}");
                counts.push(n);
            }
            assert!(counts[1] > counts[0], "{name}: {counts:?}");
            assert_eq!(y.logs.iter().filter(|l| l.contains("step=skeleton")).count(), 1, "{name}");
            // The skeleton is no item: the keys find nothing to stand on.
            y.zone = Zone::Grid;
            y.key(Key::Down);
            y.key(Key::Right);
            assert_eq!(y.focus_of(&y.cur.clone()), 0, "{name}");
            // The answer: cards (or the 5 playlists) and no skeleton.
            y.poll();
            let line = draw_once(&mut y, &ctx, 1280.0, 720.0);
            assert_eq!(skeleton_of(&line), None, "{name}: {line}");
            assert_eq!(y.status(), None, "{name}");
        }
        // An empty or failed answer: the state of the page, no skeleton.
        for (state, text) in [("empty", EMPTY_FEED), ("network", NETWORK_ERROR)] {
            let spy = Spy::new(Some(state));
            let mut y = Yt::new(spy, Arc::new(|| {})).sync();
            y.enter();
            assert_eq!(skeleton_of(&draw_once(&mut y, &ctx, 1280.0, 720.0)), Some(skel::count(&Sec::Home, 1280.0 - home::NAV_W, 720.0 - 80.0)));
            y.poll();
            let line = draw_once(&mut y, &ctx, 1280.0, 720.0);
            assert_eq!((skeleton_of(&line), y.status().map(|s| s.0)), (None, Some(text)), "{state}");
        }
    }

    /// REQ-YT-102: the next page adds one row of skeletons under the cards; the cards, the focus
    /// and the scroll stay.
    #[test]
    fn next_page_adds_a_row_of_skeletons() {
        let ctx = egui::Context::default();
        let (mut y, _) = yt(None);
        y.zone = Zone::Grid;
        y.key(Key::Down);
        let before = ids(&y, &Sec::Home);
        let focus = y.focus_of(&Sec::Home);
        // The first draw asks for the page, the next one shows the row.
        draw_once(&mut y, &ctx, 1280.0, 1080.0);
        let line = draw_once(&mut y, &ctx, 1280.0, 1080.0);
        assert!(line.contains("skeleton_row=1"), "{line}");
        assert!(!line.contains(" skeleton="), "{line}");
        assert_eq!(ids(&y, &Sec::Home), before);
        let scroll = |l: &str| l.split("scroll=").nth(1).and_then(|t| t.split(' ').next()).map(str::to_string);
        let s0 = scroll(&line);
        let line = draw_once(&mut y, &ctx, 1280.0, 1080.0);
        assert_eq!(scroll(&line), s0);
        // The page arrives: the first cards are the same, the new ones follow, the focus stays.
        y.poll();
        let after = ids(&y, &Sec::Home);
        assert!(after.len() > before.len());
        assert_eq!(after[..before.len()], before[..]);
        assert_eq!(y.focus_of(&Sec::Home), focus);
        let line = draw_once(&mut y, &ctx, 1280.0, 1080.0);
        assert!(!line.contains("skeleton_row"), "{line}");
    }

    /// Every page has one card and the token `t0`; the next pages are `pages`, then the last page
    /// again.
    struct Pages {
        pages: Vec<(usize, Option<&'static str>)>,
        asked: Mutex<Vec<String>>,
    }

    impl Pages {
        fn page(cards: usize, next: Option<&str>) -> Page {
            let card = FakeYt::load(&fixtures()).unwrap().home().unwrap().cards[0].clone();
            Page { cards: vec![card; cards], next: next.map(|t| Continuation { kind: YcKind::Browse, token: t.into() }), history_off: false, logged_out: false, nudge: false, chips: Vec::new(), shorts: Vec::new() }
        }
    }

    impl YtSource for Pages {
        fn home(&self) -> Res<Page> {
            Ok(Pages::page(1, Some("t0")))
        }
        fn subscriptions(&self) -> Res<Page> {
            self.home()
        }
        fn playlists(&self) -> Res<Vec<YtPlaylist>> {
            Ok(Vec::new())
        }
        fn playlist(&self, _: &str) -> Res<Page> {
            self.home()
        }
        fn search(&self, _: &str) -> Res<Page> {
            self.home()
        }
        fn more(&self, next: &Continuation) -> Res<Page> {
            let mut asked = self.asked.lock().unwrap();
            let (cards, token) = self.pages[asked.len().min(self.pages.len() - 1)];
            asked.push(next.token.clone());
            Ok(Pages::page(cards, token))
        }
    }

    /// Draw and poll 12 times in a window that shows all the cards. The tokens that were asked
    /// for, the last layout line, the log, and whether 沒有更多影片 was drawn under the cards.
    fn scroll_to_end(sec: Sec, pages: &[(usize, Option<&'static str>)]) -> (Vec<String>, String, String, bool) {
        let src = Arc::new(Pages { pages: pages.to_vec(), asked: Mutex::default() });
        let mut y = Yt::new(src.clone(), Arc::new(|| {})).sync();
        y.show(sec.clone());
        y.request(sec, false);
        y.poll();
        let ctx = egui::Context::default();
        for _ in 0..12 {
            draw_once(&mut y, &ctx, 1280.0, 2400.0);
            y.poll();
        }
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 2400.0));
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| y.draw(ui, screen, Instant::now(), &mut |_, _, _| None));
        out.textures_delta.clear();
        let texts: Vec<(String, f32)> = out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some((t.galley.text().to_string(), t.pos.y)) } else { None }).collect();
        let title = Pages::page(1, None).cards[0].title.clone();
        let last_card = texts.iter().filter(|(t, _)| *t == title).map(|(_, y)| *y).fold(0.0, f32::max);
        let end = texts.iter().any(|(t, y)| t == END_OF_LIST && last_card > 0.0 && *y > last_card);
        let asked = src.asked.lock().unwrap().clone();
        (asked, y.layout_line.clone().unwrap_or_default(), y.logs.join("\n"), end)
    }

    /// DEF-YT-HOME-MORE: home, subscriptions, a playlist and the search go on while there is a
    /// token (an empty page too), and stop at a repeated token, after 3 empty pages, or without
    /// a token. Then 沒有更多影片 is under the cards.
    #[test]
    fn next_pages_go_on_and_stop_the_same_way_on_every_page() {
        for sec in [Sec::Home, Sec::Subs, Sec::Playlist("PLfake1".into()), Sec::Search] {
            let name = sec.name();
            // Two empty pages, a card (the count starts again), two empty pages, the last page.
            let (asked, line, log, end) = scroll_to_end(sec.clone(), &[(0, Some("t1")), (0, Some("t2")), (1, Some("t3")), (0, Some("t4")), (0, Some("t5")), (1, None)]);
            assert_eq!(asked, ["t0", "t1", "t2", "t3", "t4", "t5"], "{name}");
            assert!(end && line.contains("items=3 ") && line.contains(" end=1"), "{name}: {line}");
            assert!(log.contains("more=true cards=0 next=true") && log.contains("more=true cards=1 next=false") && !log.contains("stop="), "{name}: {log}");
            // The token of the page before comes again.
            let (asked, _, log, end) = scroll_to_end(sec.clone(), &[(1, Some("t1")), (1, Some("t1"))]);
            assert_eq!(asked, ["t0", "t1"], "{name}");
            assert!(end && log.contains("next=false stop=same-token"), "{name}: {log}");
            // Three pages without a card.
            let (asked, _, log, end) = scroll_to_end(sec, &[(0, Some("t1")), (0, Some("t2")), (0, Some("t3")), (1, Some("t4"))]);
            assert_eq!(asked, ["t0", "t1", "t2"], "{name}");
            assert!(end && log.contains("next=false stop=empty-pages"), "{name}: {log}");
        }
    }

    /// REQ-FML-040, the counterexample of `docs/formal/player.md` section 6.1: a token that is not
    /// the one of the page before comes again. It is not sent twice, although every page has a card.
    #[test]
    fn an_older_token_is_not_sent_again() {
        let (asked, line, log, end) = scroll_to_end(Sec::Home, &[(1, Some("t1")), (1, Some("t0"))]);
        assert_eq!(asked, ["t0", "t1"]);
        assert!(end && line.contains("items=3 ") && line.contains(" end=1"), "{line}");
        assert_eq!(log.matches("next=false stop=same-token").count(), 1, "{log}");
    }

    /// REQ-YT-112 (b): next pages without a card, at the end of the page: the skeleton row stays
    /// and the page does not move until the list ends.
    #[test]
    fn empty_next_pages_do_not_move_the_page() {
        let card = Pages::page(1, None).cards[0].clone();
        let src = Arc::new(Pages { pages: vec![(0, Some("t1")), (0, Some("t2")), (6, None)], asked: Mutex::default() });
        let mut y = Yt::new(src.clone(), Arc::new(|| {})).sync();
        y.enter();
        y.poll();
        y.secs.get_mut(&Sec::Home).unwrap().cards = vec![card; 6];
        let mut w = Win::new(y);
        assert_eq!(src.asked.lock().unwrap().len(), 1, "asked for, the reply waits");
        w.frame(16, vec![moved(700.0, 400.0)]);
        for _ in 0..10 {
            w.frame(16, vec![notch(-1.0)]);
        }
        w.run(0, 600);
        let at = w.at(0);
        assert!(at.0 > 0.0 && at.0 == at.1);
        for n in 2..=3 {
            w.y.poll();
            w.frame(16, vec![]);
            assert_eq!((w.at(0), src.asked.lock().unwrap().len()), (at, n), "an empty page");
            assert!(w.y.layout_line.as_ref().unwrap().contains("skeleton_row=1"));
        }
        w.y.poll();
        w.frame(16, vec![]);
        assert_eq!(w.at(0), at, "the page with cards");
        assert_eq!(w.y.cards_of(&Sec::Home).len(), 12);
    }

    /// No 沒有更多影片 while a next page is there or on its way, nor under the playlists.
    #[test]
    fn no_end_line_before_the_end() {
        let ctx = egui::Context::default();
        let (mut y, _) = yt(None);
        assert!(!draw_once(&mut y, &ctx, 1280.0, 1080.0).contains("end=1"));
        assert!(!draw_once(&mut y, &ctx, 1280.0, 1080.0).contains("end=1"));
        y.pick_nav(2);
        y.poll();
        assert!(!draw_once(&mut y, &ctx, 1280.0, 1080.0).contains("end=1"));
    }

    /// REQ-YT-103: a card is there with its text and its picture box before the picture, and
    /// opens (展開) the watch page.
    #[test]
    fn a_card_opens_before_its_picture_arrives() {
        let ctx = egui::Context::default();
        let (mut y, _) = yt(None);
        let line = draw_once(&mut y, &ctx, 1280.0, 720.0);
        let m = home::cards(1280.0 - home::NAV_W);
        assert!(line.contains(&format!("card={:.0}x{:.0}", m.thumb.x, m.thumb.y)), "{line}");
        y.open_page(0);
        assert!(y.watch.is_some());
        assert_eq!(y.opened.as_deref(), Some("vid-001"));
    }

    /// The pulse stays in the grey range, from dark to light and back.
    #[test]
    fn skeleton_pulse_range() {
        for k in 0..32 {
            let g = skel::color(k as f64 * skel::PERIOD / 32.0).r();
            assert!((skel::DARK..=skel::LIGHT).contains(&g), "{g}");
        }
        assert_eq!(skel::color(0.0).r(), skel::DARK);
        assert_eq!(skel::color(skel::PERIOD / 2.0).r(), skel::LIGHT);
    }

    /// REQ-YT-095 (1), (3) at the page: in the anonymous mode the home has cards, the pages of
    /// the account say 登入後可用 and the 登入 button starts the browser login.
    #[test]
    fn anonymous_mode_pages() {
        let (mut y, _) = yt(Some("anon"));
        assert!(!y.cards_of(&Sec::Home).is_empty());
        y.pick_nav(1);
        y.poll();
        assert_eq!(y.status(), Some((NOT_LOGGED_IN, LOGIN_HINT)));
        assert_eq!(NOT_LOGGED_IN, "登入後可用");
        y.pick_nav(2);
        y.poll();
        assert_eq!(y.load_of(&Sec::Playlists), Some(Load::Failed(Fail::NotLoggedIn)));
        y.relogin_clicked();
        assert!(y.logs.iter().any(|l| l == "relogin start service=youtube"));
    }

    /// The home without a recommendation: the text, the trending cards under it, the focus in
    /// the search field once; `Esc` comes back to the home.
    #[test]
    fn home_nudge_text_and_search_focus() {
        for (state, cards) in [("nudge", false), ("nudge-cards", true)] {
            let (mut y, _) = yt(Some(state));
            y.poll();
            assert_eq!(y.cur, Sec::Search, "{state}");
            assert!(y.editing, "{state}");
            y.key(Key::Esc);
            assert_eq!(y.cur, Sec::Home);
            assert_eq!(y.cards_of(&Sec::Home).is_empty(), !cards, "{state}");
            assert_eq!(y.status(), if cards { None } else { Some((NUDGE, "")) }, "{state}");
        }
    }

    /// F5 asks a failed page again; the reply of an older request is dropped.
    #[test]
    fn retry_and_stale_replies() {
        let (mut y, spy) = yt(Some("network"));
        assert_eq!(y.load_of(&Sec::Home), Some(Load::Failed(Fail::Network)));
        y.key(Key::Retry);
        y.poll();
        assert_eq!(spy.calls(), ["home", "home"]);
        // Two requests of one page: the first reply is stale.
        let (mut y, _) = yt(None);
        y.request(Sec::Home, false);
        y.request(Sec::Home, false);
        y.poll();
        assert_eq!(y.logs.iter().filter(|l| l.starts_with("youtube reply dropped")).count(), 1);
        assert_eq!(y.load_of(&Sec::Home), Some(Load::Ready));
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("omniplay-ytui-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }


    /// A source that is not logged in until `logged` is set; its login file is in a temp dir.
    struct Relog {
        inner: FakeYt,
        file: PathBuf,
        logged: std::sync::atomic::AtomicBool,
    }
    impl YtSource for Relog {
        fn home(&self) -> Res<Page> {
            if self.logged.load(std::sync::atomic::Ordering::SeqCst) { self.inner.home() } else { Err(Error::NotLoggedIn) }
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
        fn login_file(&self) -> Option<PathBuf> {
            Some(self.file.clone())
        }
    }

    /// REQ-YT-100: `first-card` is written once per home or search load, not before the cards
    /// are there, and not for a next page.
    #[test]
    fn first_card_line_once_per_load() {
        let mut y = Yt::new(Arc::new(FakeYt::load(&fixtures()).unwrap()), Arc::new(|| {})).sync();
        let n = |y: &Yt, page: &str| y.logs.iter().filter(|l| l.starts_with(&format!("youtube load page={page} step=first-card t="))).count();
        y.enter();
        y.note_first_card();
        assert_eq!(n(&y, "home"), 0, "no card yet");
        y.poll();
        y.note_first_card();
        y.note_first_card();
        assert_eq!(n(&y, "home"), 1, "{:?}", y.logs);
        y.request(Sec::Home, false);
        y.poll();
        y.note_first_card();
        assert_eq!(n(&y, "home"), 2, "{:?}", y.logs);
        y.show(Sec::Search);
        y.request(Sec::Search, false);
        y.poll();
        y.note_first_card();
        assert_eq!(n(&y, "search"), 1, "{:?}", y.logs);
    }

    /// REQ-YT-094 (3): a not-logged-in page does not end the program; a new cookie file
    /// (modification time) reloads the page within 3 s. Only a temp directory is touched.
    #[test]
    fn login_expired_reloads_on_cookie_change() {
        let dir = tmp("relogin");
        let file = dir.join("cookies.txt");
        let src = Arc::new(Relog { inner: FakeYt::load(&fixtures()).unwrap(), file: file.clone(), logged: false.into() });
        let mut y = Yt::new(src.clone(), Arc::new(|| {})).sync();
        y.enter();
        y.poll();
        assert_eq!(y.load_of(&Sec::Home), Some(Load::Failed(Fail::NotLoggedIn)));
        assert!(y.logs.iter().any(|l| l == "relogin watch service=youtube every_s=2"), "{:?}", y.logs);
        std::thread::sleep(std::time::Duration::from_millis(300));
        src.logged.store(true, std::sync::atomic::Ordering::SeqCst);
        std::fs::write(&file, "SID=x\n").unwrap();
        let t = std::time::Instant::now();
        while y.load_of(&Sec::Home) != Some(Load::Ready) && t.elapsed() < std::time::Duration::from_secs(3) {
            y.poll();
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert_eq!(y.load_of(&Sec::Home), Some(Load::Ready), "{:?}", y.logs);
        assert!(y.logs.iter().any(|l| l == "relogin reload service=youtube"));
        y.poll();
        assert!(y.logs.iter().any(|l| l == "relogin watch stopped service=youtube"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A source whose home answers `loggedOut` with cards. `refresh_ok`: the refresh result.
    struct LoggedOut {
        inner: FakeYt,
        refresh_ok: bool,
        cookie: bool,
        homes: std::sync::atomic::AtomicUsize,
        refreshes: std::sync::atomic::AtomicUsize,
    }
    impl YtSource for LoggedOut {
        fn home(&self) -> Res<Page> {
            self.homes.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            self.inner.home().map(|mut p| {
                p.logged_out = true;
                p
            })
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
        fn login_file(&self) -> Option<PathBuf> {
            Some(tmp("logged-out").join("cookies.txt"))
        }
        fn has_cookie(&self) -> bool {
            self.cookie
        }
        fn refresh_login(&self) -> Res<()> {
            self.refreshes.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if self.refresh_ok { Ok(()) } else { Err(Error::NotLoggedIn) }
        }
    }

    fn logged_out_yt(refresh_ok: bool) -> (Yt, Arc<LoggedOut>) {
        logged_out_yt_with(refresh_ok, true)
    }

    fn logged_out_yt_with(refresh_ok: bool, cookie: bool) -> (Yt, Arc<LoggedOut>) {
        let src = Arc::new(LoggedOut { inner: FakeYt::load(&fixtures()).unwrap(), refresh_ok, cookie, homes: 0.into(), refreshes: 0.into() });
        let mut y = Yt::new(src.clone(), Arc::new(|| {})).sync();
        y.enter();
        y.poll();
        (y, src)
    }

    /// REQ-YT-094 (decision 209): `loggedOut` and a failed refresh: the cards stay, the notice
    /// shows, no login-expired page. The refresh runs once.
    #[test]
    fn logged_out_refresh_failed_shows_notice_with_cards() {
        let (mut y, src) = logged_out_yt(false);
        y.poll();
        assert_eq!(y.load_of(&Sec::Home), Some(Load::Ready));
        assert!(!y.cards_of(&Sec::Home).is_empty());
        assert!(y.login_notice);
        assert_eq!(src.refreshes.load(std::sync::atomic::Ordering::SeqCst), 1);
        y.request(Sec::Home, false);
        y.poll();
        assert_eq!(src.refreshes.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert!(y.logs.iter().any(|l| l == "relogin watch service=youtube every_s=2"), "{:?}", y.logs);
    }

    /// REQ-YT-250 (g): after the failed refresh the home is asked once more.
    #[test]
    fn logged_out_refresh_failed_asks_the_home_again() {
        let (mut y, src) = logged_out_yt(false);
        assert!(y.login_notice);
        y.poll();
        y.poll();
        assert_eq!(src.homes.load(std::sync::atomic::Ordering::SeqCst), 2);
        assert_eq!(y.load_of(&Sec::Home), Some(Load::Ready));
    }

    /// The same when the first home has no card and the search field is over it: the home gets
    /// its cards and no empty search is sent.
    #[test]
    fn failed_refresh_under_the_search_field_asks_the_home() {
        let src = Arc::new(Nudge { inner: FakeYt::load(&fixtures()).unwrap(), homes: 0.into(), cookie: true });
        let mut y = Yt::new(src.clone(), Arc::new(|| {})).sync();
        y.enter();
        y.poll();
        assert_eq!(y.cur, Sec::Search);
        assert!(y.login_notice);
        y.poll();
        assert_eq!(src.homes.load(std::sync::atomic::Ordering::SeqCst), 2);
        assert!(!y.cards_of(&Sec::Home).is_empty());
        assert_eq!(y.load_of(&Sec::Search), None);
    }

    /// REQ-YT-251 (b), (c): an unusable file gives a catalog without a cookie, and it still
    /// counts as a cookie file, so the refresh runs. A dead cookie gives none either.
    #[test]
    fn unusable_or_dead_cookie_makes_an_anonymous_catalog() {
        let _g = crate::youtube_login::DEAD_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::youtube_login::clear_dead();
        let dir = tmp("partial");
        let file = dir.join("cookies");
        let src = RealYt::with(file.clone(), dir.join("no-such-helper"));
        let sent = |s: &RealYt| {
            s.catalog().unwrap();
            s.cur.lock().unwrap().as_ref().unwrap().0.clone()
        };
        std::fs::write(&file, "LOGIN_INFO=a; __Secure-3PAPISID=b; __Secure-3PSID=c").unwrap();
        assert_eq!(sent(&src), None);
        assert!(src.has_cookie());
        std::fs::write(&file, "SAPISID=a").unwrap();
        assert_eq!(sent(&src).as_deref(), Some("SAPISID=a"));
        crate::youtube_login::mark_dead("SAPISID=a");
        let dead = sent(&src);
        crate::youtube_login::clear_dead();
        assert_eq!(dead, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `RealYt` decides the cookie of each home request, `FakeYt` answers it. The refresh fails as
    /// in `RealYt::refresh_login`: the cookie is marked dead.
    struct CookieLog {
        real: RealYt,
        inner: FakeYt,
        sent: Mutex<Vec<Option<String>>>,
    }
    impl YtSource for CookieLog {
        fn home(&self) -> Res<Page> {
            self.real.catalog()?;
            let cookie = self.real.cur.lock().unwrap().as_ref().unwrap().0.clone();
            self.sent.lock().unwrap().push(cookie);
            self.inner.home().map(|p| Page { logged_out: true, ..p })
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
        fn has_cookie(&self) -> bool {
            self.real.has_cookie()
        }
        fn refresh_login(&self) -> Res<()> {
            crate::youtube_login::mark_dead(&self.real.cookie_text().unwrap());
            Err(Error::NotLoggedIn)
        }
    }

    /// REQ-YT-250 (g): the home request after the failed refresh has no cookie. With an unusable
    /// file the first one has none either.
    #[test]
    fn home_request_after_a_failed_refresh_has_no_cookie() {
        let _g = crate::youtube_login::DEAD_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = tmp("cookie-log");
        let run = |text: &str| {
            crate::youtube_login::clear_dead();
            let file = dir.join("cookies");
            std::fs::write(&file, text).unwrap();
            let src = Arc::new(CookieLog { real: RealYt::with(file, dir.join("no-such-helper")), inner: FakeYt::load(&fixtures()).unwrap(), sent: Mutex::default() });
            let mut y = Yt::new(src.clone(), Arc::new(|| {})).sync();
            y.enter();
            y.poll();
            y.poll();
            y.poll();
            let sent = src.sent.lock().unwrap().clone();
            (y.login_notice, sent)
        };
        let expired = run("SAPISID=a");
        let partial = run("LOGIN_INFO=a; __Secure-3PAPISID=b");
        crate::youtube_login::clear_dead();
        assert_eq!(expired, (true, vec![Some("SAPISID=a".to_string()), None]));
        assert_eq!(partial, (true, vec![None, None]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A source whose first home is the nudge text and whose later homes have cards.
    struct Nudge {
        inner: FakeYt,
        homes: std::sync::atomic::AtomicUsize,
        cookie: bool,
    }
    impl YtSource for Nudge {
        fn home(&self) -> Res<Page> {
            if self.homes.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
                Ok(Page { cards: Vec::new(), next: None, history_off: false, logged_out: true, nudge: true, chips: Vec::new(), shorts: Vec::new() })
            } else {
                self.inner.home()
            }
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
        fn has_cookie(&self) -> bool {
            self.cookie
        }
    }

    /// Y-ANON Redo 3: the home is the nudge text; a play ends: the home is asked once more and
    /// has cards. A home with cards is not asked again at the next end of a play.
    #[test]
    fn nudge_home_is_reloaded_once_after_a_play() {
        let src = Arc::new(Nudge { inner: FakeYt::load(&fixtures()).unwrap(), homes: 0.into(), cookie: false });
        let mut y = Yt::new(src.clone(), Arc::new(|| {})).sync();
        y.enter();
        y.poll();
        assert!(y.cards_of(&Sec::Home).is_empty());
        assert_eq!(y.cur, Sec::Search, "the focus went to the search field");
        y.reload_nudge();
        y.poll();
        assert_eq!(src.homes.load(std::sync::atomic::Ordering::SeqCst), 2);
        assert!(y.cards_of(&Sec::Home).len() >= 3);
        assert_eq!(y.logs.iter().filter(|l| *l == "youtube home reload after=play").count(), 1);
        y.reload_nudge();
        y.poll();
        assert_eq!(src.homes.load(std::sync::atomic::Ordering::SeqCst), 2, "a home with cards is not asked again");
    }

    /// REQ-YT-094: no cookie file is not an expired login. `loggedOut` runs no refresh and shows
    /// no notice; with a cookie file the refresh runs once.
    #[test]
    fn logged_out_without_a_cookie_file_runs_no_refresh() {
        let (mut y, src) = logged_out_yt_with(false, false);
        y.poll();
        assert_eq!(src.refreshes.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert!(!y.login_notice);
        assert_eq!(y.load_of(&Sec::Home), Some(Load::Ready));
        assert!(!y.cards_of(&Sec::Home).is_empty());
        assert!(y.logs.iter().any(|l| l == "youtube logged_out=1 refresh skip=no-cookie"), "{:?}", y.logs);
        let (mut y, src) = logged_out_yt_with(false, true);
        y.poll();
        assert_eq!(src.refreshes.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert!(y.login_notice);
    }

    /// A good refresh: no notice, the page is asked for once more.
    #[test]
    fn logged_out_refresh_ok_rereads_once() {
        let (mut y, src) = logged_out_yt(true);
        y.poll();
        y.poll();
        assert!(!y.login_notice);
        assert_eq!(src.homes.load(std::sync::atomic::Ordering::SeqCst), 2);
        assert_eq!(src.refreshes.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(y.load_of(&Sec::Home), Some(Load::Ready));
    }

    /// REQ-YT-065 (1) and (2) at the source: no cookie file is the anonymous mode: the account
    /// pages are `NotLoggedIn` before any helper or request, home and search need the helper; a
    /// cookie and no helper is `NotInstalled`.
    #[test]
    fn real_source_states() {
        let dir = tmp("real");
        let missing_helper = dir.join("no-such-helper");
        let none = RealYt::with(dir.join("no-cookie"), missing_helper.clone());
        assert_eq!(none.subscriptions().unwrap_err(), Error::NotLoggedIn);
        assert_eq!(none.playlists().unwrap_err(), Error::NotLoggedIn);
        assert_eq!(none.playlist("PL1").unwrap_err(), Error::NotLoggedIn);
        assert_eq!(none.home().unwrap_err(), Error::NotInstalled);
        assert_eq!(none.search("x").unwrap_err(), Error::NotInstalled);
        let cookie = dir.join("cookies.txt");
        std::fs::write(&cookie, "SID=x\n").unwrap();
        let no_helper = RealYt::with(cookie.clone(), missing_helper);
        assert_eq!(no_helper.home().unwrap_err(), Error::NotInstalled);
        assert_eq!(Fail::of(&Error::Http(500)), Fail::Http);
        assert_eq!(Fail::of(&Error::Network), Fail::Network);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fake_watch_has_the_texts_of_the_web_layout() {
        let dir = std::env::temp_dir().join(format!("nf-yt-watch-full-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(FAKE_HOME), r#"{"cards":[]}"#).unwrap();
        std::fs::write(dir.join("youtube-watch-default.json"), r##"{"description":"a 00:39","views":"9 次","tags":["#Bun"],"avatar":"a.png","subscribed":true,"comment_sorts":[{"title":"最新","token":"new"}],"chapters":[{"title":"c","start":0,"thumbnail":"c.png"}]}"##).unwrap();
        std::fs::write(dir.join("youtube-comments-new.json"), r#"{"comments":[{"author":"x","text":"t","by_channel":true,"pinned":"置頂"}]}"#).unwrap();
        let f = FakeYt::load(&dir).unwrap().with_state(None);
        let (w, m) = f.watch_full("v", None).unwrap();
        assert_eq!(w.description, "a 00:39");
        assert!(w.chapters[0].thumbnail.as_deref().is_some_and(|t| t.ends_with("c.png")));
        assert_eq!(m.description[1], yc::TextPart::Time { text: "00:39".into(), secs: 39 });
        assert_eq!((m.views.as_deref(), m.tags[0].query.as_str(), m.subscribed, m.date), (Some("9 次"), "#Bun", true, None));
        let c = f.comments(&m.comment_sorts[0].token).unwrap().comments;
        assert!(c[0].by_channel && c[0].pinned.is_some() && c[0].avatar.is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn card_without_a_thumbnail_is_dropped_and_all_dropped_is_a_changed_protocol() {
        let dir = tmp("drop");
        std::fs::write(dir.join(FAKE_HOME), r#"{"cards":[{"id":"a","title":"t","thumbnail":"x.png"},{"id":"b","title":"t"}]}"#).unwrap();
        std::fs::write(dir.join("youtube-subscriptions.json"), r#"{"cards":[{"id":"a"},{"title":"t"}]}"#).unwrap();
        let f = FakeYt::load(&dir).unwrap();
        assert_eq!(f.home().unwrap().cards.len(), 1);
        assert_eq!(f.subscriptions().unwrap_err(), Error::ProtocolChanged("videoId".into()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_directory_without_the_home_file_has_no_youtube() {
        let dir = tmp("none");
        assert!(FakeYt::load(&dir).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn grid_metrics() {
        // 1280 wide window: the main area is 1060.
        let m = metrics(1060.0);
        assert_eq!((m.cols, m.card_w, m.thumb_h), (3, 318.0, 179.0));
        assert_eq!(m.row_h, 179.0 + st::TEXT_H + st::ROW_GAP);
        // Narrow: one column at least; wide: more columns, cards never narrower than the least.
        assert_eq!(metrics(200.0).cols, 1);
        for w in [700.0, 900.0, 1400.0, 1700.0] {
            let m = metrics(w);
            assert!(m.card_w >= st::CARD_MIN_W, "{w}");
            assert!(m.cols as f32 * m.card_w + (m.cols as f32 - 1.0) * st::GAP + 2.0 * st::PAD <= w + 0.5, "{w}");
        }
    }

    /// REQ-YT-061: the keys move in the list, `Enter` opens, and the pages follow.
    #[test]
    fn keyboard_in_the_list_and_the_grid() {
        let (mut y, spy) = yt(Some("nochips"));
        y.zone = Zone::Nav(0);
        assert_eq!(y.key(Key::Down), KeyOut::None);
        assert_eq!(y.zone, Zone::Nav(1));
        y.key(Key::Enter);
        y.poll();
        assert_eq!(y.cur, Sec::Subs);
        y.key(Key::Down);
        y.key(Key::Down);
        assert_eq!(y.zone, Zone::Nav(2), "the list stops at its end");
        y.key(Key::Enter);
        y.poll();
        assert_eq!(y.cur, Sec::Playlists);
        assert_eq!(spy.calls(), ["home", "subscriptions", "playlists"]);
        // Up from the first item goes to the top bar.
        y.key(Key::Up);
        y.key(Key::Up);
        assert_eq!(y.key(Key::Up), KeyOut::Bar);
        // The home page: 2 columns.
        y.pick_nav(0);
        y.view = Vec2::new(1280.0, 640.0);
        let cols = y.cols();
        assert_eq!(cols, 2);
        y.key(Key::Right);
        assert_eq!(y.zone, Zone::Grid);
        y.key(Key::Right);
        assert_eq!(y.focus_of(&Sec::Home), 1);
        y.key(Key::Right);
        assert_eq!(y.focus_of(&Sec::Home), 1, "the right end of a line");
        y.key(Key::Down);
        assert_eq!(y.focus_of(&Sec::Home), 3);
        y.key(Key::Left);
        y.key(Key::Left);
        y.key(Key::Left);
        assert_eq!((y.zone, y.focus_of(&Sec::Home)), (Zone::Nav(0), 2), "the left end goes back to the list");
        y.zone = Zone::Grid;
        y.secs.get_mut(&Sec::Home).unwrap().focus = 0;
        assert_eq!(y.key(Key::Up), KeyOut::Bar);
        // Enter on a card asks for the watch page, nothing else.
        y.key(Key::Down);
        y.key(Key::Enter);
        assert_eq!(y.opened.as_deref(), Some("vid-003"));
        assert!(y.logs.iter().any(|l| l == "youtube open video=vid-003"));
    }

    /// A short last line: `↓` goes to the last item.
    #[test]
    fn down_into_a_short_last_line() {
        let (mut y, _) = yt(None);
        y.zone = Zone::Grid;
        y.view = Vec2::new(220.0 + 1060.0, 600.0);
        assert_eq!(y.cols(), 2);
        // 12 cards, 2 per line: the last line is full. Remove 1: a line of 1.
        y.secs.get_mut(&Sec::Home).unwrap().cards.pop();
        y.secs.get_mut(&Sec::Home).unwrap().focus = 9;
        y.key(Key::Down);
        assert_eq!(y.focus_of(&Sec::Home), 10);
        y.key(Key::Down);
        assert_eq!(y.focus_of(&Sec::Home), 10, "the last line stays");
    }

    /// REQ-YT-060: YouTube is not a service of the home; its item is in the bar only while the
    /// window has the pages.
    #[test]
    fn youtube_is_not_a_home_service_and_the_bar_item_needs_the_pages() {
        use crate::browse_home::Nav;
        use crate::service::ServiceId;
        let mut m = crate::browse::Model::new(&[ServiceId::Netflix, ServiceId::Disney], Instant::now());
        assert!(!m.bar_items().contains(&Nav::YouTube));
        m.nav.yt = Some(Yt::new(Spy::new(None), Arc::new(|| {})));
        let items = m.bar_items();
        let at = items.iter().position(|n| *n == Nav::YouTube).expect("the item");
        assert_eq!(items[at + 1], Nav::Search, "after the pages, before 搜尋");
        assert_eq!(Nav::YouTube.label(), "YouTube");
        assert!(!m.home_services().contains(&ServiceId::YouTube));
    }

    // ---- Y-SCROLL-PARITY (REQ-YT-110 to 112) ----

    use egui::{Event, Modifiers, MouseWheelUnit, PointerButton, TouchPhase};
    use std::time::Duration;

    /// A window of 1280 x 720 with the pages under a top bar of 80, frames at chosen times.
    struct Win {
        y: Yt,
        ctx: egui::Context,
        now: Instant,
        size: Vec2,
        /// The shapes of the last frame.
        shapes: Vec<egui::Shape>,
    }

    impl Win {
        fn new(y: Yt) -> Win {
            Win::sized(y, 1280.0, 720.0)
        }

        fn sized(y: Yt, w: f32, h: f32) -> Win {
            let mut w = Win { y, ctx: egui::Context::default(), now: Instant::now(), size: Vec2::new(w, h), shapes: Vec::new() };
            // The watch page is measured by the first frame and in range from the second on.
            w.frame(0, vec![]);
            w.frame(0, vec![]);
            w
        }

        /// One frame `ms` later, as the window does it: the scroll input, the key, the drawing.
        fn frame(&mut self, ms: u64, events: Vec<Event>) {
            self.now += Duration::from_millis(ms);
            let screen = Rect::from_min_size(Pos2::ZERO, self.size);
            let (y, now) = (&mut self.y, self.now);
            let input = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
            let mut out = self.ctx.run_ui(input, |ui| {
                y.scroll_input(ui.ctx(), now, true, None);
                for (k, yk) in [(egui::Key::ArrowDown, Key::Down), (egui::Key::Enter, Key::Enter)] {
                    if ui.ctx().input(|i| i.key_pressed(k)) {
                        y.key(yk);
                    }
                }
                for (k, p) in PageKey::KEYS {
                    if !y.editing && ui.ctx().input(|i| i.key_pressed(k)) {
                        y.key(Key::Page(p));
                    }
                }
                y.draw(ui, Rect::from_min_max(Pos2::new(0.0, 80.0), screen.max), now, &mut |_, _, _| None);
            });
            out.textures_delta.clear();
            self.shapes = out.shapes.into_iter().map(|s| s.shape).collect();
        }

        /// The position and target of pane `i` of the shown page.
        fn at(&self, i: usize) -> (f32, f32) {
            match &self.y.watch {
                Some(w) => w.scroll_at(i),
                None => {
                    let s = &self.y.secs[&self.y.cur].scroll;
                    (s.pos(0), s.target(0))
                }
            }
        }

        /// Frames of 16 ms for `ms`: the positions of pane `i`, the current one first.
        fn run(&mut self, i: usize, ms: u64) -> Vec<f32> {
            let mut v = vec![self.at(i).0];
            for _ in 0..ms / 16 {
                self.frame(16, vec![]);
                v.push(self.at(i).0);
            }
            v
        }

        /// Press at `x`,`y` and `n` moves of `dy` every 10 ms.
        fn drag(&mut self, x: f32, y: f32, dy: f32, n: u32) {
            self.frame(16, vec![moved(x, y), button(x, y, true)]);
            for k in 1..=n {
                self.frame(10, vec![moved(x, y + dy * k as f32)]);
            }
        }
    }

    fn moved(x: f32, y: f32) -> Event {
        Event::PointerMoved(Pos2::new(x, y))
    }

    fn button(x: f32, y: f32, pressed: bool) -> Event {
        Event::PointerButton { pos: Pos2::new(x, y), button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
    }

    fn wheel(unit: MouseWheelUnit, phase: TouchPhase, dy: f32) -> Event {
        Event::MouseWheel { unit, delta: Vec2::new(0.0, dy), phase, source: egui::MouseWheelSource::Unknown, modifiers: Modifiers::NONE }
    }

    fn notch(dy: f32) -> Event {
        wheel(MouseWheelUnit::Line, TouchPhase::Move, dy)
    }

    fn key(key: egui::Key) -> Event {
        Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }
    }

    /// Where the shown page rests near `x`: the home between two rows (REQ-YT-182).
    fn rest(w: &Win, x: f32) -> f32 {
        if w.y.watch.is_some() { x } else { w.y.secs[&w.y.cur].scroll.rest(x) }
    }

    fn rising(v: &[f32]) -> bool {
        v.windows(2).all(|w| w[1] >= w[0])
    }

    /// Every scrolling page with its pane and a place over it: the home, the search results, a
    /// playlist, the 2 columns of the watch page.
    fn pages() -> Vec<(&'static str, Win, usize, f32)> {
        // Two pages of cards: more than 3 screens.
        let mut home = yt(None).0;
        home.request(Sec::Home, true);
        home.poll();
        let mut search = yt(None).0;
        search.open_search();
        search.query = "x".into();
        search.submit();
        search.poll();
        let mut list = yt(None).0;
        list.show(Sec::Playlist("PLfake3".into()));
        list.poll();
        let watch = || {
            let mut y = yt(None).0;
            y.open_page(0);
            y.poll();
            let w = y.watch.as_mut().unwrap();
            w.activate(watch::Item::Comments);
            w.poll();
            y
        };
        vec![("home", Win::new(home), 0, 700.0), ("search", Win::new(search), 0, 700.0), ("playlist", Win::new(list), 0, 700.0), ("watch", Win::new(watch()), 0, 300.0), ("related", Win::new(watch()), 1, 1100.0)]
    }

    /// REQ-UX-099 (1), (4) on each page: 1 notch is 120 points in 400 ms, notches add up (at
    /// least), a notch back goes back from where it is, the ends hold.
    #[test]
    fn wheel_moves_every_page_as_the_home_page() {
        for (name, mut w, i, x) in pages() {
            // Up at the top: nothing.
            w.frame(16, vec![moved(x, 400.0), notch(1.0)]);
            assert_eq!(w.at(i), (0.0, 0.0), "{name}");
            w.frame(16, vec![notch(-1.0)]);
            assert_eq!(w.at(i), (0.0, 120.0), "{name}");
            let v = w.run(i, 400);
            assert!(rising(&v) && v.iter().filter(|p| **p > 0.0 && **p < 120.0).count() >= 8, "{name}: {v:?}");
            assert_eq!(w.at(i), (120.0, 120.0), "{name}: {v:?}");
            for _ in 0..3 {
                w.frame(33, vec![notch(-1.0)]);
            }
            let to = w.at(i).1;
            assert!(to >= 480.0, "{name}: {to}");
            // The other way: it brakes, then goes back; no jump.
            let before = w.at(i).0;
            w.frame(16, vec![notch(1.0)]);
            let v = w.run(i, 1200);
            assert!((v[0] - before).abs() < 70.0 && v.windows(2).all(|p| (p[1] - p[0]).abs() < 70.0), "{name}: {before} {v:?}");
            assert!(w.at(i).0 < to && w.at(i).0 == w.at(i).1, "{name}: {v:?}");
            // The end: no way past it, and no way back.
            for _ in 0..60 {
                w.frame(16, vec![notch(-1.0)]);
                w.y.poll();
            }
            let v = w.run(i, 1504);
            assert!(rising(&v) && w.at(i).0 == w.at(i).1, "{name}: {v:?}");
            assert!(w.at(i).0 >= 2.0 * 528.0, "{name}: 3 screens of content, {}", w.at(i).0);
            if name == "watch" || name == "related" {
                assert_eq!(w.at(1 - i), (0.0, 0.0), "{name}: only the column under the pointer");
            }
        }
    }

    /// REQ-UX-069 (1), (2), (4), (5) on each page: a drag moves the page with the hand and is no
    /// click; a slow release stays, a fast one goes on; a press only stops it.
    #[test]
    fn drag_and_fling_on_every_page() {
        for (name, mut w, i, x) in pages() {
            let open = |w: &Win| (w.y.opened.clone(), w.y.watch.as_ref().map(|p| (p.card.video_id.clone(), p.wants_play())));
            let page = open(&w);
            w.drag(x, 600.0, -10.0, 30);
            assert_eq!(w.at(i), (300.0, 300.0), "{name}");
            w.frame(200, vec![button(x, 300.0, false)]);
            w.run(i, 400);
            let still = rest(&w, 300.0);
            assert_eq!(w.at(i), (still, still), "{name}: too slow to go on");
            assert_eq!(open(&w), page, "{name}: a drag opens nothing");
            // 200 points in 50 ms: it goes on, then a press stops it and opens nothing.
            w.drag(x, 600.0, -20.0, 10);
            w.frame(1, vec![button(x, 400.0, false)]);
            let v = w.run(i, 200);
            assert!(rising(&v) && *v.last().unwrap() > still + 250.0, "{name}: {v:?}");
            w.frame(16, vec![button(x, 400.0, true)]);
            let at = w.at(i);
            assert_eq!(at.0, at.1, "{name}");
            w.frame(16, vec![button(x, 400.0, false)]);
            w.run(i, 100);
            assert_eq!((w.at(i), open(&w)), (at, page), "{name}: the press only stops");
        }
    }

    /// REQ-UX-069 (4), (12) (d): 4 points are a click, 10 are a drag; a press on a wheel movement
    /// stops it and opens the card.
    #[test]
    fn click_and_drag_threshold() {
        let start = || {
            let mut w = Win::new(yt(None).0);
            w.frame(16, vec![moved(400.0, 220.0)]);
            w
        };
        for (d, opens) in [(4.0, true), (10.0, false)] {
            let mut w = start();
            w.frame(16, vec![button(400.0, 220.0, true)]);
            w.frame(16, vec![moved(400.0, 220.0 - d)]);
            w.frame(16, vec![button(400.0, 220.0 - d, false)]);
            assert_eq!(w.y.take_play().is_some(), opens, "{d}");
        }
        let mut w = start();
        w.frame(16, vec![notch(-1.0)]);
        w.frame(80, vec![]);
        w.frame(16, vec![button(400.0, 220.0, true)]);
        assert_eq!(w.at(0).0, w.at(0).1);
        w.frame(16, vec![button(400.0, 220.0, false)]);
        assert!(w.y.take_play().is_some());
    }

    /// REQ-UX-069 (8): a touchpad sequence moves the page with the fingers, then flings, with
    /// `End` or 100 ms after its last move.
    #[test]
    fn touchpad_moves_and_flings() {
        let pad = |phase, dy| wheel(MouseWheelUnit::Point, phase, dy);
        for ended in [true, false] {
            let mut w = Win::new(yt(None).0);
            w.frame(16, vec![moved(700.0, 400.0), pad(TouchPhase::Start, 0.0)]);
            for _ in 0..10 {
                w.frame(10, vec![pad(TouchPhase::Move, -30.0)]);
            }
            assert_eq!(w.at(0), (300.0, 300.0));
            if ended {
                w.frame(1, vec![pad(TouchPhase::End, 0.0)]);
            } else {
                w.frame(90, vec![]);
                assert_eq!(w.at(0), (300.0, 300.0), "not yet");
                w.frame(20, vec![]);
            }
            let v = w.run(0, 300);
            assert!(rising(&v) && *v.last().unwrap() > 400.0, "{v:?}");
            let src = if ended { "src=ended" } else { "src=timeout" };
            assert!(w.y.logs.iter().any(|l| l.starts_with("youtube drag end page") && l.ends_with(src)), "{:?}", w.y.logs);
        }
    }

    /// REQ-YT-111: the arrow keys bring the focused item into view with an animation and no
    /// fling; on the open comments `↓` moves the left column.
    #[test]
    fn arrow_keys_scroll_smoothly() {
        for (name, mut w, i, _) in pages() {
            let view = 720.0 - 80.0 - if i == 1 || name == "watch" { st::WATCH_BACK_H } else if name == "home" { 0.0 } else { st::HEAD_H };
            match name {
                "watch" => w.y.watch.as_mut().unwrap().focus = watch::Item::Comments,
                "related" => w.y.watch.as_mut().unwrap().focus = watch::Item::Related(0),
                _ => w.y.zone = Zone::Grid,
            }
            for n in 0..6 {
                let from = w.at(i).0;
                w.frame(16, vec![key(egui::Key::ArrowDown)]);
                let v = w.run(i, 256);
                assert!(rising(&v) && v[1..].iter().all(|p| *p <= w.at(i).1), "{name} {n}: {v:?}");
                assert_eq!(w.at(i).0, w.at(i).1, "{name} {n}: stopped");
                if w.at(i).0 > from {
                    assert!(v.iter().filter(|p| **p > from && **p < w.at(i).0).count() >= 8, "{name} {n}: {v:?}");
                }
            }
            assert!(w.at(i).0 > 0.0, "{name}");
            assert!(!w.y.logs.iter().any(|l| l.contains("fling") || l.contains("drag")), "{name}");
            // The focused item is in view.
            let (top, h) = match name {
                "home" => {
                    let m = home::cards(1280.0 - home::NAV_W);
                    (home::ROW_GAP + (w.y.focus_of(&w.y.cur) / m.cols) as f32 * m.row_h, m.row_h - home::ROW_GAP)
                }
                "playlist" => {
                    let m = metrics(1280.0 - st::NAV_W);
                    ((w.y.focus_of(&w.y.cur) / m.cols) as f32 * m.row_h, m.row_h - st::ROW_GAP)
                }
                "search" => (w.y.focus_of(&w.y.cur) as f32 * search_row_h(), search_row_h() - st::ROW_GAP),
                "related" => (36.0 + 6.0 * (st::WATCH_REL_H + st::WATCH_REL_GAP), st::WATCH_REL_H),
                _ => continue,
            };
            let at = w.at(i).0;
            assert!(top >= at && top + h <= at + view, "{name}: {top} + {h} in {at} + {view}");
        }
    }

    /// The rows of the grid of page `name`: columns, row height, view height, and the space over
    /// the first row, under a row and under the last one.
    fn grid_of(name: &str) -> (usize, f32, f32, [f32; 3]) {
        let (view, grid, m) = (720.0 - 80.0, [0.0, st::ROW_GAP, st::BOTTOM_PAD], metrics(1280.0 - st::NAV_W));
        match name {
            "home" => {
                let m = home::cards(1280.0 - home::NAV_W);
                (m.cols, m.row_h, view, [home::ROW_GAP, home::ROW_GAP, -home::ROW_GAP])
            }
            "search" => (1, search_row_h(), view - st::HEAD_H, grid),
            _ => (m.cols, m.row_h, view - st::HEAD_H, grid),
        }
    }

    /// REQ-PLAY-079 on the grid pages: `Page Down` is one view (the home: whole rows), the focus stays in its column and
    /// is fully in view; `Page Up` goes back; `Home` and `End` go to the first and the last loaded
    /// row; at the ends nothing moves.
    #[test]
    fn page_keys_on_the_grid_pages() {
        for (name, mut w, i, _) in pages().into_iter().take(3) {
            let (cols, row_h, view, [above, gap, under]) = grid_of(name);
            let cur = w.y.cur.clone();
            let col = 1.min(cols - 1);
            w.y.secs.get_mut(&cur).unwrap().focus = col;
            w.frame(16, vec![key(egui::Key::PageDown)]);
            let max = w.y.secs[&cur].len().div_ceil(cols) as f32 * row_h;
            let page = if name == "home" { (view / row_h).floor() * row_h } else { view };
            let to = page.min(above + max + under - view);
            assert_eq!(w.at(i).1, to, "{name}");
            let v = w.run(i, 1200);
            assert!(rising(&v) && w.at(i) == (to, to), "{name}: {v:?}");
            let f = w.y.focus_of(&cur);
            let top = above + (f / cols) as f32 * row_h;
            assert!(f % cols == col && top >= w.at(i).0 - 0.5 && top + row_h - gap <= w.at(i).0 + view + 0.5, "{name}: {f}");
            w.frame(16, vec![key(egui::Key::PageUp)]);
            w.run(i, 1200);
            let f = w.y.focus_of(&cur);
            assert_eq!((w.at(i), f % cols), ((0.0, 0.0), col), "{name}");
            for (k, f) in [(egui::Key::PageUp, f), (egui::Key::Home, col)] {
                w.frame(16, vec![key(k)]);
                assert_eq!((w.at(i), w.y.focus_of(&cur)), ((0.0, 0.0), f), "{name}");
            }
            let n = w.y.secs[&cur].len();
            w.frame(16, vec![key(egui::Key::End)]);
            let f = w.y.focus_of(&cur);
            assert!(f / cols == (n - 1) / cols && (f % cols == col || f == n - 1), "{name}: {f} of {n}");
            let end = w.at(i).1;
            assert!(above + (f / cols) as f32 * row_h + row_h - gap <= end + view, "{name}: the row is in view");
            assert_eq!(*w.run(i, 2500).last().unwrap(), end, "{name}");
            w.frame(16, vec![key(egui::Key::Home)]);
            assert_eq!((w.at(i).1, w.y.focus_of(&cur)), (0.0, col), "{name}");
        }
    }

    /// REQ-PLAY-079 (6), REQ-YT-182 (8): on the home a page key goes to a place between two rows in
    /// one movement, one way, and nothing moves after it.
    #[test]
    fn page_keys_go_straight_to_a_row() {
        let start = || {
            let mut w = pages().remove(0).1;
            w.y.zone = Zone::Grid;
            w
        };
        let falling = |v: &[f32]| v.windows(2).all(|w| w[1] <= w[0]);
        let mut w = start();
        assert_eq!((w.y.secs[&Sec::Home].scroll.view(PAGE), grid_of("home").1), (640.0, 190.0));
        for (k, to) in [(egui::Key::PageDown, 570.0), (egui::Key::PageUp, 0.0), (egui::Key::PageDown, 570.0), (egui::Key::PageDown, 1140.0), (egui::Key::PageUp, 570.0)] {
            let from = w.at(PAGE).0;
            w.frame(16, vec![key(k)]);
            assert_eq!(w.at(PAGE).1, to, "{k:?} from {from}");
            let v = w.run(PAGE, 1600);
            assert!(if to > from { rising(&v) } else { falling(&v) }, "{k:?}: {v:?}");
            assert_eq!(w.at(PAGE), (to, to), "{k:?}");
            assert!(!w.y.secs[&Sec::Home].scroll.unsettled(), "{k:?}: no way to a row after it");
            let r = w.y.thumb(w.y.focus_of(&Sec::Home));
            assert!(r.top() >= 80.0 && r.bottom() <= 720.0, "{k:?}: {r}");
        }
        // Two quick presses add up; the wheel adds to the movement, and then the page aligns.
        let mut w = start();
        w.frame(16, vec![key(egui::Key::PageDown)]);
        w.frame(100, vec![key(egui::Key::PageDown)]);
        assert!(rising(&w.run(PAGE, 1600)));
        assert_eq!(w.at(PAGE), (1140.0, 1140.0));
        assert!(!w.y.secs[&Sec::Home].scroll.unsettled());
        let mut w = start();
        w.frame(16, vec![moved(700.0, 400.0), key(egui::Key::PageDown)]);
        w.frame(100, vec![notch(-1.0)]);
        assert!(w.at(PAGE).1 > 570.0);
        w.run(PAGE, 2000);
        assert_eq!(w.at(PAGE).0 % 190.0, 0.0);
        // A press stops it between two places: it aligns after the release.
        let mut w = start();
        w.frame(16, vec![key(egui::Key::PageDown)]);
        w.run(PAGE, 200);
        w.frame(16, vec![button(700.0, 400.0, true)]);
        let (at, to) = w.at(PAGE);
        assert!(at == to && at > 0.0 && at < 570.0, "{at} {to}");
        w.frame(16, vec![button(700.0, 400.0, false)]);
        w.y.take_play();
        w.run(PAGE, 400);
        assert_eq!(w.at(PAGE).0 % 190.0, 0.0, "from {at}");
    }

    /// The places of the page keys: the end of the page, a row of skeletons under the last loaded
    /// row, a page that got longer (from 500, its old end, to a row), a view lower than a row.
    #[test]
    fn page_keys_at_the_ends_of_the_rows() {
        let now = Instant::now();
        let go = |view: f32, end: f32, max: f32, from: f32, k: PageKey| {
            let mut s: Scroll<1> = Scroll::new(["page"]);
            s.set_rows(190.0, end, now);
            s.place(0, Rect::from_min_size(Pos2::ZERO, Vec2::new(100.0, view)), max + view, now);
            s.key_to(0, from, now);
            s.page_key(0, k, end, now + Duration::from_secs(1)).1
        };
        let (down, up) = (PageKey::PageDown, PageKey::PageUp);
        assert_eq!(go(640.0, 500.0, 500.0, 0.0, down), 500.0, "the end");
        assert_eq!(go(640.0, 500.0, 500.0, 500.0, down), 500.0, "at the end");
        assert_eq!(go(640.0, 500.0, 690.0, 0.0, down), 570.0, "over the skeletons");
        assert_eq!(go(640.0, 1640.0, 1640.0, 500.0, down), 1140.0, "from the old end");
        assert_eq!(go(640.0, 1640.0, 1640.0, 1640.0, up), 1140.0);
        assert_eq!(go(640.0, 500.0, 500.0, 500.0, up), 0.0);
        assert_eq!(go(100.0, 1640.0, 1640.0, 190.0, down), 380.0, "a low view");
        assert_eq!(go(100.0, 1640.0, 1640.0, 380.0, up), 190.0, "a low view");
    }

    /// `End` asks for the next page once; the page stays when it comes. The next `End` goes to the
    /// new last row. From the left list and the chips the keys go to the grid too.
    #[test]
    fn end_key_asks_for_the_next_page_once() {
        let (y, spy) = yt(None);
        let mut w = Win::new(y);
        let more = |spy: &Spy| spy.calls().iter().filter(|c| c.starts_with("more:")).count();
        let n = w.y.cards_of(&Sec::Home).len();
        w.y.zone = Zone::Nav(0);
        w.frame(16, vec![key(egui::Key::End)]);
        assert_eq!(w.y.zone, Zone::Grid);
        let (f, end) = (w.y.focus_of(&Sec::Home), w.at(0).1);
        // The new cards come before it stops: the end then was the end of the page (REQ-PLAY-079).
        for _ in 0..100 {
            w.frame(16, vec![]);
            w.y.poll();
        }
        assert_eq!((more(&spy), w.at(0), w.y.focus_of(&Sec::Home)), (1, (end, end), f));
        assert!(w.y.cards_of(&Sec::Home).len() > n);
        w.frame(16, vec![key(egui::Key::End)]);
        assert!(w.at(0).1 > end && w.y.focus_of(&Sec::Home) > f);
        // The new last row, with the line under it (沒有更多影片), is at the lower edge.
        assert!(w.y.secs[&Sec::Home].ended());
        let ((cols, row_h, view, [above, _, under]), n) = (grid_of("home"), w.y.cards_of(&Sec::Home).len());
        let rows = n.div_ceil(cols);
        assert_eq!((w.at(0).1, w.y.focus_of(&Sec::Home) / cols), (above + rows as f32 * row_h + END_H + under - view, rows - 1));
    }

    /// The watch page: the keys scroll the column of the focus ring, or the one under the pointer
    /// when no ring is shown; the other column stays.
    #[test]
    fn page_keys_on_the_watch_page() {
        for (name, mut w, i, x) in pages().into_iter().skip(3) {
            let watch = |w: &Win| w.y.watch.as_ref().unwrap().focus;
            w.y.watch.as_mut().unwrap().keyed = false;
            w.frame(16, vec![moved(x, 400.0)]);
            w.frame(16, vec![key(egui::Key::PageDown)]);
            let view = 720.0 - 80.0 - st::WATCH_BACK_H;
            assert_eq!(w.at(i).1, view, "{name}");
            assert_eq!(matches!(watch(&w), watch::Item::Related(_)), i == 1, "{name}: {:?}", watch(&w));
            // The ring is on now: the pointer over the other column changes nothing.
            w.frame(16, vec![moved(1400.0 - x, 400.0)]);
            w.run(i, 800);
            w.frame(16, vec![key(egui::Key::PageUp)]);
            w.run(i, 800);
            assert_eq!((w.at(i), w.at(1 - i)), ((0.0, 0.0), (0.0, 0.0)), "{name}");
            w.frame(16, vec![key(egui::Key::End)]);
            let last = if i == 1 { watch::Item::Related(19) } else { watch::Item::Comments };
            assert_eq!(watch(&w), last, "{name}");
            let end = w.at(i).1;
            assert!(end > view, "{name}: {end}");
            w.frame(16, vec![key(egui::Key::Home)]);
            assert_eq!((w.at(i).1, watch(&w)), (0.0, if i == 1 { watch::Item::Related(0) } else { watch::Item::Player }), "{name}");
        }
    }

    /// The page of the video that plays, kept after the user left it, asks for no comments: 60
    /// frames with the wheel turning. The same frames on the page itself do ask.
    #[test]
    fn a_kept_watch_page_asks_for_no_comments() {
        for leave in [true, false] {
            let (mut y, spy) = yt(None);
            y.open_page(0);
            y.poll();
            y.watch.as_mut().unwrap().play_now();
            assert!(y.take_play().is_some());
            let mut w = Win::new(y);
            assert!(w.y.watch.as_ref().unwrap().data.as_ref().unwrap().comments.is_some(), "the video has comments");
            let comments = |spy: &Spy| spy.calls().iter().filter(|c| c.starts_with("comments")).count();
            assert_eq!(comments(&spy), 0);
            if leave {
                w.y.leave();
            }
            w.frame(16, vec![moved(300.0, 400.0)]);
            for _ in 0..60 {
                w.frame(16, vec![notch(-0.1)]);
                w.y.poll();
            }
            assert_eq!((w.y.kept.is_some(), w.y.watch.is_none()), (leave, leave));
            assert_eq!(comments(&spy) > 0, !leave, "{:?}", spy.calls());
        }
    }

    /// While the search field is in use, `Home` moves its cursor and the page stays.
    #[test]
    fn home_and_page_down_in_the_search_field() {
        let mut w = pages().remove(1).1;
        w.y.query.clear();
        w.y.editing = true;
        w.frame(16, vec![]);
        w.frame(16, vec![]);
        w.frame(16, vec![Event::Text("abc".into())]);
        w.frame(16, vec![key(egui::Key::Home)]);
        w.frame(16, vec![Event::Text("x".into())]);
        w.frame(16, vec![key(egui::Key::PageDown)]);
        w.frame(16, vec![key(egui::Key::End)]);
        w.frame(16, vec![Event::Text("y".into())]);
        assert_eq!((w.y.query.as_str(), w.at(0)), ("xabcy", (0.0, 0.0)));
    }

    /// REQ-YT-112 (a), (b), (c), (e): the next page is asked for once at the drawn position and
    /// moves nothing; the bar is black from the first moved frame; `Enter` stops the scrolling.
    #[test]
    fn scrolling_with_the_next_page_the_bar_and_the_watch_page() {
        let (y, spy) = yt(None);
        let mut w = Win::new(y);
        let more = |spy: &Spy| spy.calls().iter().filter(|c| c.starts_with("more:")).count();
        assert!(!w.y.scrolled() && more(&spy) == 0);
        w.frame(16, vec![moved(700.0, 400.0), notch(-1.0)]);
        w.frame(16, vec![]);
        assert!(w.at(0).0 > 0.0 && w.y.scrolled());
        w.run(0, 300);
        // Fast enough for the end of the first page: asked for when the position is there.
        w.drag(700.0, 600.0, -5.0, 10);
        w.frame(1, vec![button(700.0, 550.0, false)]);
        let target = w.at(0).1;
        assert!(w.at(0).0 < target && more(&spy) == 0, "{:?}", w.at(0));
        let mut last = w.at(0).0;
        for _ in 0..100 {
            w.frame(16, vec![]);
            w.y.poll();
            let (pos, to) = w.at(0);
            assert_eq!(to, target);
            assert!(pos >= last && pos - last < 60.0, "{last} {pos}");
            last = pos;
        }
        assert_eq!((more(&spy), w.y.cards_of(&Sec::Home).len()), (1, 20));
        // A fling, then `Enter` and 展開: the watch page opens and the home stays where it was.
        w.y.zone = Zone::Grid;
        w.drag(700.0, 300.0, 20.0, 10);
        w.frame(1, vec![button(700.0, 500.0, false)]);
        w.frame(16, vec![]);
        w.frame(16, vec![key(egui::Key::Enter)]);
        assert!(w.y.take_play().is_some());
        w.y.expand();
        assert!(w.y.shows_playing());
        let s = &w.y.secs[&Sec::Home].scroll;
        let at = s.pos(0);
        assert_eq!(at, s.target(0));
        w.run(0, 200);
        w.y.key(Key::Esc);
        w.frame(16, vec![]);
        w.run(0, 400);
        let still = rest(&w, at);
        assert!((still - at).abs() <= home::cards(1280.0 - home::NAV_W).row_h / 2.0);
        assert_eq!(w.at(0), (still, still), "back at the same place, only the row it stopped in is made whole");
    }

    // ---- Y-HOME-CHIPS (REQ-YT-130, 132) ----

    /// Calls after the ones in `n`.
    fn asked(spy: &Spy, n: usize) -> Vec<String> {
        spy.calls().split_off(n)
    }

    /// The texts of one frame of 1280 x 720 with their places, and the layout line.
    fn texts(y: &mut Yt) -> (Vec<(String, Pos2)>, String) {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
        let mut out = egui::Context::default().run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| y.draw(ui, screen, Instant::now(), &mut |_, _, _| None));
        out.textures_delta.clear();
        let t = out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some((t.galley.text().to_string(), t.pos)) } else { None }).collect();
        (t, y.layout_line.clone().unwrap_or_default())
    }

    /// REQ-YT-181 (a): with or without chips the cards start at the same place.
    #[test]
    fn chips_are_drawn_only_when_the_home_has_them() {
        let first = "三十分鐘做完的夜市小吃";
        let at = |t: &[(String, Pos2)], s: &str| t.iter().find(|(x, _)| x == s).map(|(_, p)| *p);
        let (mut y, _) = yt(None);
        assert_eq!((y.chips().0.len(), y.chips().1), (20, 0));
        let (with, line) = texts(&mut y);
        assert!(at(&with, "全部").is_some() && line.ends_with(" chips=20 chip=0"), "{line}");
        let (mut y, _) = yt(Some("nochips"));
        let (without, line) = texts(&mut y);
        assert_eq!((y.load_of(&Sec::Home), at(&without, "全部")), (Some(Load::Ready), None));
        assert_eq!(at(&without, first), at(&with, first));
        assert!(at(&with, first).is_some() && !line.contains("chip"), "{line}");
    }

    /// REQ-YT-130, 131: a chip replaces the cards, its own next page follows, the selected chip
    /// sends nothing, the first chip reads the home again.
    #[test]
    fn a_chip_replaces_the_cards_and_the_first_one_reads_the_home() {
        let (mut y, spy) = yt(None);
        y.request(Sec::Home, true);
        y.poll();
        let n = spy.calls().len();
        y.pick_chip(1);
        assert_eq!((y.load_of(&Sec::Home), y.chips().1), (Some(Load::Loading), 1), "the mark moves at once");
        let (t, line) = texts(&mut y);
        assert!(line.contains("skeleton=") && t.iter().any(|(x, _)| x == "料理"), "{line}");
        y.poll();
        assert_eq!(ids(&y, &Sec::Home), (220..226).map(|n| format!("vid-{n}")).collect::<Vec<_>>());
        assert_eq!(y.chips().0.len(), 20);
        y.request(Sec::Home, true);
        y.poll();
        assert_eq!(y.cards_of(&Sec::Home).len(), 10);
        y.pick_chip(1);
        assert_eq!(asked(&spy, n), ["chip:chip2", "more:chip2b"]);
        // Chip 3 has no next page.
        y.pick_chip(2);
        y.poll();
        y.request(Sec::Home, true);
        assert_eq!(asked(&spy, n + 2), ["chip:chip3"]);
        y.pick_chip(0);
        y.poll();
        assert_eq!(asked(&spy, n + 3), ["home"]);
        assert_eq!((ids(&y, &Sec::Home).len(), y.chips().1, y.chips().0.len()), (12, 0, 20));
        let log = y.logs.join("\n");
        assert!(log.contains("youtube chip select index=2") && !log.contains("chip3") && !log.contains("單車"), "{log}");
    }

    /// Two chips before an answer: only the last one shows.
    #[test]
    fn the_last_of_two_quick_chips_wins() {
        let (mut y, _) = yt(None);
        y.pick_chip(3);
        y.pick_chip(4);
        y.poll();
        assert_eq!((ids(&y, &Sec::Home)[0].as_str(), y.chips().1), ("vid-250", 4));
        assert!(y.logs.iter().any(|l| l == "youtube reply dropped page=home"));
    }

    /// REQ-YT-131: a failed chip shows the status under the bar; F5 and the way back ask for the
    /// same chip; the keyboard reaches the chips.
    #[test]
    fn a_failed_chip_keeps_the_bar() {
        let (mut y, spy) = yt(None);
        y.pick_chip(19);
        y.poll();
        assert_eq!((y.load_of(&Sec::Home), y.chips().0.len(), y.chips().1), (Some(Load::Failed(Fail::Protocol)), 20, 19));
        let (t, line) = texts(&mut y);
        assert!(t.iter().any(|(x, _)| x == PROTOCOL_CHANGED) && t.iter().any(|(x, _)| x == "全部"));
        assert!(line.ends_with(" chips=20 chip=19"), "{line}");
        y.key(Key::Retry);
        y.poll();
        y.pick_nav(1);
        y.pick_nav(0);
        y.poll();
        assert_eq!(asked(&spy, 1), ["chip:chip20", "chip:chip20", "subscriptions", "chip:chip20"]);
        y.key(Key::Right);
        assert_eq!(y.zone, Zone::Nav(0), "no card to go to");
        for _ in 0..3 {
            y.key(Key::Down);
        }
        assert_eq!((y.zone, y.secs[&Sec::Home].chip_focus), (Zone::Chips, 0));
        y.key(Key::Right);
        assert_eq!(y.zone, Zone::Chips, "no card to go to");
        for _ in 0..18 {
            y.key(Key::Down);
        }
        y.key(Key::Enter);
        y.poll();
        assert_eq!((y.chips().1, y.load_of(&Sec::Home)), (18, Some(Load::Ready)));
    }

    /// REQ-YT-181 (4), REQ-YT-132 (2), (3): from the first column to the selected chip, down,
    /// `Enter`, to the first card; the choice stays after the watch page and the subscriptions, with no request.
    #[test]
    fn chip_keys_and_the_choice_stays() {
        let (mut y, spy) = yt(None);
        y.zone = Zone::Grid;
        assert_eq!((y.key(Key::Left), y.zone), (KeyOut::None, Zone::Chips));
        y.key(Key::Down);
        y.key(Key::Down);
        assert_eq!(y.chips().1, 0, "the focus alone selects nothing");
        y.key(Key::Enter);
        y.poll();
        assert_eq!((y.chips().1, y.zone), (2, Zone::Chips));
        y.key(Key::Right);
        assert_eq!((y.zone, y.focus_of(&Sec::Home)), (Zone::Grid, 0));
        let cards = ids(&y, &Sec::Home);
        assert_eq!(cards[0], "vid-230");
        y.key(Key::Enter);
        assert!(y.take_play().is_some());
        y.pick_nav(1);
        y.poll();
        y.pick_nav(0);
        assert_eq!((y.chips().1, ids(&y, &Sec::Home)), (2, cards));
        assert_eq!(asked(&spy, 1), ["chip:chip3", "watch:vid-230:-", "subscriptions"]);
        // Up from the first cards goes to the top bar; the list and the chips are one column.
        y.zone = Zone::Grid;
        assert_eq!((y.key(Key::Up), y.zone), (KeyOut::Bar, Zone::Grid));
        y.key(Key::Left);
        y.key(Key::Up);
        y.key(Key::Up);
        y.key(Key::Up);
        assert_eq!(y.zone, Zone::Nav(2));
        y.key(Key::Down);
        assert_eq!((y.zone, y.secs[&Sec::Home].chip_focus, y.chips().1), (Zone::Chips, 0, 2));
        // A new window starts with the chip of the answer.
        assert_eq!(yt(None).0.chips().1, 0);
    }

    // ---- Y-HOME-STYLE (REQ-YT-180 to 183) ----

    /// The home with `n` cards in a window of 1920 x 1080, and no next page.
    fn style(n: usize) -> Win {
        style_spy(n).0
    }

    fn style_spy(n: usize) -> (Win, Arc<Spy>) {
        let (mut y, spy) = yt(None);
        let s = y.secs.get_mut(&Sec::Home).unwrap();
        let (cards, chip) = (s.cards.clone(), yc::Chip { text: "第 21 個".into(), token: Some("chip19".into()), selected: false });
        s.cards = cards.iter().cycle().take(n).cloned().collect();
        s.next = None;
        s.chips.push(chip);
        (Win::sized(y, 1920.0, 1080.0), spy)
    }

    impl Win {
        /// The texts of the last frame: text, place, rows.
        fn texts(&self) -> Vec<(String, Pos2, usize)> {
            self.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = s { Some((t.galley.text().to_string(), t.pos, t.galley.rows.len())) } else { None }).collect()
        }

        fn text(&self, s: &str) -> Pos2 {
            self.texts().iter().find(|(t, ..)| t == s).unwrap_or_else(|| panic!("no {s}")).1
        }

        fn circles(&self) -> Vec<(Pos2, f32)> {
            self.shapes.iter().filter_map(|s| if let egui::Shape::Circle(c) = s { Some((c.center, c.radius)) } else { None }).collect()
        }

        /// The pointer is over the cards, then `n` notches down.
        fn notches(&mut self, n: u32) {
            self.frame(16, vec![moved(1000.0, 600.0)]);
            for _ in 0..n {
                self.frame(16, vec![notch(-1.0)]);
            }
        }

        /// Frames until the page moves no more by itself (not the way to a row): the position there.
        fn until_still(&mut self) -> f32 {
            for _ in 0..300 {
                self.frame(16, vec![]);
                let (at, to) = self.at(PAGE);
                if at == to {
                    return at;
                }
            }
            panic!("it does not stop");
        }

        /// The upper edge of the cards is between two rows, and cuts no card.
        fn assert_between_rows(&self) {
            let (at, h) = (self.at(PAGE).0, home::cards(1920.0 - home::NAV_W).row_h);
            assert_eq!(self.at(PAGE).1, at, "it rests");
            assert!((at / h - (at / h).round()).abs() < 0.001, "{at} of {h}");
            for (_, r) in &self.y.thumbs {
                assert!(r.bottom() <= 80.5 || r.top() >= 80.0 + home::ROW_GAP - 0.5, "{r}");
            }
        }
    }

    /// REQ-YT-180 (1) to (4) and `docs/design/Y-HOME-STYLE.md` section 2.
    #[test]
    fn home_cards_are_two_columns_with_the_text_at_the_right() {
        let mut w = style(12);
        w.y.secs.get_mut(&Sec::Home).unwrap().cards[1].title = "很長的標題".repeat(40);
        w.frame(16, vec![]);
        let (a, b, c) = (w.y.thumb(0), w.y.thumb(1), w.y.thumb(2));
        assert_eq!((a.size(), a.left(), a.top()), (Vec2::new(340.0, 191.0), 260.0 + 48.0, 80.0 + 36.0));
        assert_eq!((a.top(), a.left()), (b.top(), c.left()), "2 columns");
        assert_eq!(b.left() - (a.left() + 758.0), 48.0, "the space between the columns");
        assert_eq!(c.top() - a.bottom(), 36.0, "the space between the rows");
        // The title: 3 of its rows, the last one ends with an ellipsis, beside the picture.
        let long = w.shapes.iter().find_map(|s| if let egui::Shape::Text(t) = s { t.galley.text().starts_with("很長").then(|| t.clone()) } else { None }).unwrap();
        assert_eq!((long.galley.rows.len(), long.galley.size().y), (3, 90.0));
        assert!(long.galley.elided);
        assert!(long.galley.rows[2].glyphs.last().is_some_and(|g| g.chr == '…'));
        assert!(long.pos.x > b.right() && long.pos.x + long.galley.size().x <= 1920.0 - 48.0);
        // The cards are in the order of the answer, no heading.
        let shown: Vec<_> = w.y.thumbs.iter().map(|(i, _)| *i).collect();
        assert!(shown.windows(2).all(|p| p[0] < p[1]) && !w.texts().iter().any(|(t, ..)| t == "推薦影片"));
        // The play grows from the picture of the second column.
        w.frame(16, vec![moved(b.right() + 100.0, b.center().y), button(b.right() + 100.0, b.center().y, true)]);
        w.frame(16, vec![button(b.right() + 100.0, b.center().y, false)]);
        assert!(w.y.take_play().is_some());
        assert_eq!(w.y.from, Some(b));
    }

    /// `style(n)` with 2 Shorts shelves of 9 cards after 1 and 3 rows of videos; every second card
    /// has a badge.
    fn with_shorts(n: usize) -> Win {
        shorts_win(n).0
    }

    /// `with_shorts` with the spy of the source, to count the requests.
    fn shorts_win(n: usize) -> (Win, Arc<Spy>) {
        let (mut w, spy) = style_spy(n);
        let s = w.y.secs.get_mut(&Sec::Home).unwrap();
        let of = |id: String| {
            let card = YtCard { video_id: id.clone(), title: format!("短片 {id}"), channel: String::new(), channel_id: None, length_secs: 0, published: None, avatar: None, ..s.cards[0].clone() };
            YtShort { card, badge: if id.ends_with(['0', '2']) { "New".into() } else { String::new() } }
        };
        let shelf = |k: usize, before| YtShelf { before, title: "Shorts".into(), cards: (0..9).map(|i| of(format!("s{k}-{i}"))).collect() };
        s.shelves = [shelf(0, 2), shelf(1, 6)].map(|x| ShelfState::new(x, 0, &s.cards, MembersOnly::Hide)).into();
        w.frame(16, vec![]);
        w.frame(16, vec![]);
        (w, spy)
    }

    /// REQ-YT-201 (b), (c), (e): a shelf comes under the row with the last video before it.
    #[test]
    fn shorts_shelf_lines() {
        let videos = |n: usize| (0..n).map(|i| fake_card(&format!("v{i}"))).collect::<Vec<_>>();
        let shelf = |before| YtShelf { before, title: String::new(), cards: vec![YtShort { card: fake_card("s"), badge: String::new() }] };
        let one = |before, start, all: &[YtCard]| ShelfState::new(shelf(before), start, all, MembersOnly::Hide);
        let cards = |start, len| Line::Cards { start, len };
        let all = videos(12);
        // 4 and 10 videos before them: under rows 2 and 5.
        assert_eq!(lines(12, 2, &[one(4, 0, &all), one(10, 0, &all)]), [cards(0, 2), cards(2, 2), Line::Shelf(0), cards(4, 2), cards(6, 2), cards(8, 2), Line::Shelf(1), cards(10, 2)]);
        // 3 videos: under row 2, whose second card is the video after the shelf.
        assert_eq!(lines(6, 2, &[one(3, 0, &all)]), [cards(0, 2), cards(2, 2), Line::Shelf(0), cards(4, 2)]);
        assert_eq!(lines(4, 2, &[one(0, 0, &all)]), [Line::Shelf(0), cards(0, 2), cards(2, 2)]);
        assert_eq!(lines(3, 2, &[one(3, 0, &all)]), [cards(0, 2), cards(2, 1), Line::Shelf(0)]);
        // A shelf of a later page stays under the 4 videos that were there.
        assert_eq!(lines(8, 2, &[one(0, 4, &all)]), [cards(0, 2), cards(2, 2), Line::Shelf(0), cards(4, 2), cards(6, 2)]);
        assert_eq!(lines(8, 2, &[one(2, 4, &all)]), [cards(0, 2), cards(2, 2), cards(4, 2), Line::Shelf(0), cards(6, 2)]);
        // The hidden videos do not count; they do when they are shown.
        let mut all = videos(6);
        all[0].members_only = true;
        all[1].members_only = true;
        let mut s = one(4, 0, &all);
        assert_eq!(s.before, 2);
        s.show(&all, MembersOnly::Dim);
        assert_eq!(s.before, 4);
    }

    /// REQ-YT-202: 5 cards of 2:3 with 16 between them, the badges, the title, no menu.
    #[test]
    fn shorts_shelf_drawing() {
        let w = with_shorts(12);
        let thumbs: Vec<Rect> = w.y.short_thumbs.iter().filter(|((k, _), _)| *k == 0).map(|(_, r)| *r).collect();
        assert_eq!(thumbs.len(), 5);
        for r in &thumbs {
            assert!((r.height() - r.width() * 1.5).abs() <= 2.0, "{r}");
        }
        assert!(thumbs.windows(2).all(|p| (p[1].left() - p[0].right() - 16.0).abs() <= 2.0));
        // Under the first row of videos, the whole width, and over the second row.
        assert!(thumbs[0].top() > w.y.thumb(0).bottom() && thumbs[0].bottom() < w.y.thumb(2).top());
        assert_eq!(thumbs[0].left(), w.y.thumb(0).left());
        assert!(thumbs[4].right() <= 1920.0 - 48.0 && thumbs[4].right() > 1920.0 - 60.0, "{}", thumbs[4]);
        let texts = w.texts();
        assert!(texts.iter().any(|(t, ..)| t == "Shorts"));
        assert!(texts.iter().any(|(t, ..)| t == "短片 s0-4") && !texts.iter().any(|(t, ..)| t == "短片 s0-5"));
        // Cards 0 and 2 of the first shelf.
        assert_eq!(texts.iter().filter(|(t, ..)| t == "New").count(), 2);
        assert_eq!(shorts::crop([1080, 1920]).size(), Vec2::new(1.0, 0.84375));
        assert_eq!(shorts::crop([400, 600]).size(), Vec2::splat(1.0));
    }

    /// REQ-YT-202 (h): `↑` and `↓` pass the shelf as one line; `←` and `→` move in it.
    #[test]
    fn shorts_shelf_keys() {
        let mut w = with_shorts(12);
        w.y.zone = Zone::Grid;
        let at = |w: &Win| {
            let s = &w.y.secs[&Sec::Home];
            (s.focus, s.shelf_focus)
        };
        // The 5th card, then `→` turns to the 2nd page (4 of the 9 cards) and its first card.
        for (key, want) in [(Key::Down, (0, Some((0, 0)))), (Key::Right, (0, Some((0, 1)))), (Key::Right, (0, Some((0, 2)))), (Key::Right, (0, Some((0, 3)))), (Key::Right, (0, Some((0, 4)))), (Key::Right, (0, Some((0, 0)))), (Key::Right, (0, Some((0, 1)))), (Key::Right, (0, Some((0, 2)))), (Key::Right, (0, Some((0, 3)))), (Key::Right, (0, Some((0, 3)))), (Key::Down, (3, None)), (Key::Up, (3, Some((0, 3)))), (Key::Left, (3, Some((0, 2)))), (Key::Up, (1, None)), (Key::Down, (1, Some((0, 3))))] {
            w.y.key(key);
            assert_eq!(at(&w), want, "{key:?}");
        }
        // Each line comes into view whole, also at the end.
        for _ in 0..10 {
            w.y.key(Key::Down);
            w.frame(16, vec![]);
            w.run(PAGE, 600);
        }
        assert_eq!(at(&w).1, None);
        assert_eq!(w.y.thumb(11).bottom(), 1080.0 - END_H);
    }

    /// REQ-YT-202 (a), (h): the 2nd page of a 9-card shelf is the 6th to 9th card, the arrows
    /// turn it with no request, and `←` on the 1st card of the 2nd page goes back to the 5th.
    #[test]
    fn shorts_shelf_pages() {
        let (mut w, spy) = shorts_win(12);
        let before = spy.calls();
        let page = |w: &Win| w.y.secs[&Sec::Home].shelves[0].page;
        let arrows = |w: &Win| w.y.shelf_arrows.iter().map(|(a, _)| *a).collect::<Vec<_>>();
        let click = |w: &mut Win, r: Rect| {
            let c = r.center();
            w.frame(16, vec![moved(c.x, c.y), button(c.x, c.y, true)]);
            w.frame(16, vec![button(c.x, c.y, false)]);
        };
        w.y.zone = Zone::Grid;
        w.y.key(Key::Down);
        w.frame(16, vec![]);
        assert_eq!(arrows(&w), [(0, true)], "the first page: only the next arrow");
        // The next arrow with the mouse: the 6th to the 9th card, and the previous arrow is there.
        let next = w.y.shelf_arrows[0].1;
        click(&mut w, next);
        assert_eq!(page(&w), 1);
        w.frame(16, vec![]);
        let texts = w.texts();
        assert!(texts.iter().any(|(t, ..)| t == "短片 s0-5") && texts.iter().any(|(t, ..)| t == "短片 s0-8"));
        assert!(!texts.iter().any(|(t, ..)| t == "短片 s0-4"));
        assert_eq!(arrows(&w), [(0, false)], "the last page: only the previous arrow");
        // `←` on the first card of the 2nd page goes back to the 5th card of the 1st.
        w.y.key(Key::Left);
        assert_eq!((page(&w), w.y.secs[&Sec::Home].shelf_focus), (0, Some((0, 4))));
        // `→` turns the page, and the previous arrow goes back with the mouse.
        w.y.key(Key::Right);
        assert_eq!(page(&w), 1);
        w.frame(16, vec![]);
        let prev = w.y.shelf_arrows[0].1;
        click(&mut w, prev);
        assert_eq!(page(&w), 0);
        w.frame(16, vec![]);
        assert_eq!(arrows(&w), [(0, true)]);
        // The first card of the first page does not move: no chip, no nav, the focus stays.
        w.y.key(Key::Left);
        w.y.key(Key::Left);
        assert_eq!((w.y.zone, w.y.secs[&Sec::Home].shelf_focus), (Zone::Grid, Some((0, 0))));
        // No request for any of the turns (REQ-YT-202 (a), (8)).
        assert_eq!(spy.calls(), before);
    }

    /// REQ-YT-202 (a), (5): a shelf of 3 cards draws 3 cards on the left, and no arrows.
    #[test]
    fn shorts_shelf_of_three_has_no_arrows() {
        let mut w = with_shorts(12);
        let s = w.y.secs.get_mut(&Sec::Home).unwrap();
        let cards = s.cards.clone();
        let shelf = YtShelf { before: 2, title: "Shorts".into(), cards: cards.iter().take(3).map(|c| YtShort { card: c.clone(), badge: String::new() }).collect() };
        s.shelves = vec![ShelfState::new(shelf, 0, &cards, MembersOnly::Hide)];
        w.frame(16, vec![]);
        assert!(w.y.shelf_arrows.is_empty());
        assert_eq!(w.y.short_thumbs.iter().filter(|((k, _), _)| *k == 0).count(), 3);
        assert!(!w.texts().iter().any(|(t, ..)| t == "<" || t == ">"));
    }

    /// REQ-YT-203: a Shorts card plays in the overlay from its picture, and nothing follows it.
    #[test]
    fn shorts_card_plays_from_its_picture() {
        let mut w = with_shorts(12);
        let r = w.y.short_thumbs.iter().find(|(at, _)| *at == (0, 1)).unwrap().1;
        let c = r.center();
        w.frame(16, vec![moved(c.x, c.y), button(c.x, c.y, true)]);
        w.frame(16, vec![button(c.x, c.y, false)]);
        assert_eq!(w.y.take_play().map(|p| p.0).as_deref(), Some("s0-1"));
        assert_eq!(w.y.from, Some(r));
        assert!(!w.y.can_autoplay() && !w.y.autoplay_next());
    }

    /// The sizes of the home in other windows (`docs/design/Y-HOME-STYLE.md` section 2).
    #[test]
    fn home_card_metrics() {
        let m = home::cards(1660.0);
        assert_eq!((m.cols, m.pad, m.col_gap, m.card_w, m.thumb, m.row_h), (2, 48.0, 48.0, 758.0, Vec2::new(340.0, 191.0), 227.0));
        let mut last = 0.0;
        for win in [500.0, 800.0, 1100.0, 1160.0, 1280.0, 1600.0, 1920.0, 2560.0, 3840.0] {
            let main = win - home::NAV_W;
            let m = home::cards(main);
            assert_eq!(m.cols, if main < home::TWO_COLS_W { 1 } else { 2 }, "{win}");
            assert!(m.cols as f32 * m.card_w + (m.cols - 1) as f32 * m.col_gap + 2.0 * m.pad <= main + 0.5, "{win}: {m:?}");
            assert!(m.row_h - home::ROW_GAP >= home::TEXT_H.max(m.thumb.y), "{win}");
            let text = m.card_w - m.thumb.x - m.text_gap - home::AVATAR - home::AVATAR_GAP;
            assert!(win < 800.0 || text >= 120.0, "{win}: {text}");
            assert!(m.cols == 1 || m.thumb.x >= last, "{win}");
            last = if m.cols == 1 { 0.0 } else { m.thumb.x };
        }
        assert_eq!(home::cards(2300.0 * 2.0).thumb.x, 510.0, "the widest picture");
    }

    /// REQ-YT-181 (1), (2), (3): the chips are under the left list, one under the other; the wheel
    /// over them moves only them; a press picks one. Only the home has them and the wider list.
    #[test]
    fn chips_are_under_the_left_list() {
        let mut w = style(40);
        let chip = |w: &Win, i: usize| w.ctx.read_response(egui::Id::unique(("yt-chip", i))).map(|r| r.interact_rect);
        let (one, two) = (chip(&w, 0).unwrap(), chip(&w, 1).unwrap());
        assert_eq!((one.height(), two.top() - one.top(), one.left(), one.right()), (44.0, 44.0, 12.0, 248.0));
        let nav = w.text("播放清單");
        assert!(one.top() > nav.y + 17.0, "{one} under {nav}");
        assert!(w.texts().iter().all(|(t, p, _)| t != "料理" || p.x < home::NAV_W));
        assert_eq!(w.y.thumb(0).top(), 80.0 + home::ROW_GAP, "nothing over the cards");
        // The wheel over the chips.
        w.frame(16, vec![moved(130.0, 700.0), notch(-1.0)]);
        w.run(PAGE, 800);
        assert!(w.y.secs[&Sec::Home].scroll.pos(CHIPS) > 0.0 && chip(&w, 5).unwrap().top() < two.top() + 4.0 * home::CHIP_H);
        assert_eq!((w.at(PAGE), w.text("播放清單")), ((0.0, 0.0), nav));
        // A drag moves them too, and picks nothing.
        w.drag(130.0, 700.0, 10.0, 30);
        w.frame(200, vec![button(130.0, 1000.0, false)]);
        w.run(PAGE, 800);
        assert_eq!((w.y.secs[&Sec::Home].scroll.pos(CHIPS), w.y.chips().1), (0.0, 0));
        // They scroll while the page waits, and stay where they are over a pick.
        let at = chip(&w, 2).unwrap().center();
        w.frame(16, vec![moved(at.x, at.y), button(at.x, at.y, true)]);
        w.frame(16, vec![button(at.x, at.y, false)]);
        assert_eq!((w.y.chips().1, w.y.load_of(&Sec::Home), w.y.zone), (2, Some(Load::Loading), Zone::Chips));
        w.frame(16, vec![notch(-1.0)]);
        w.run(PAGE, 800);
        let pos = w.y.secs[&Sec::Home].scroll.pos(CHIPS);
        assert!(pos > 0.0);
        w.y.poll();
        w.frame(16, vec![]);
        assert_eq!((ids(&w.y, &Sec::Home)[0].as_str(), w.y.secs[&Sec::Home].scroll.pos(CHIPS)), ("vid-230", pos));
        // The other pages keep their list and have no chip.
        w.y.pick_nav(1);
        w.y.poll();
        w.frame(16, vec![]);
        assert_eq!(w.y.thumb(0).left(), st::NAV_W + st::PAD);
        assert!(!w.texts().iter().any(|(t, ..)| t == "料理") && w.texts().iter().any(|(t, ..)| t == "訂閱的最新影片"));
    }

    /// REQ-YT-181 (4), (4b): from the first column to the selected chip, which comes into view.
    #[test]
    fn the_selected_chip_comes_into_view() {
        let mut w = style(40);
        let shown = |w: &Win, i: usize| w.ctx.read_response(egui::Id::unique(("yt-chip", i))).map_or(0.0, |r| r.interact_rect.height());
        // No click: the chips stay at the top.
        w.y.secs.get_mut(&Sec::Home).unwrap().chip = 20;
        w.frame(16, vec![]);
        assert!(shown(&w, 20) < home::CHIP_H);
        w.y.zone = Zone::Grid;
        w.y.key(Key::Left);
        assert_eq!((w.y.zone, w.y.secs[&Sec::Home].chip_focus), (Zone::Chips, 20));
        w.run(PAGE, 400);
        assert_eq!(shown(&w, 20), home::CHIP_H);
        // To the first card, also from further down.
        w.y.secs.get_mut(&Sec::Home).unwrap().focus = 9;
        w.y.key(Key::Right);
        assert_eq!((w.y.zone, w.y.focus_of(&Sec::Home)), (Zone::Grid, 0));
    }

    /// REQ-YT-182 (1), (2), (3): after the wheel, a fling and the arrow keys the page stops between
    /// two rows, 150 ms after it stopped and in 200 ms.
    #[test]
    fn the_home_stops_between_two_rows() {
        for n in [1, 2, 5] {
            let mut w = style(40);
            w.notches(n);
            let at = w.until_still();
            assert!(at > 0.0);
            assert!(w.run(PAGE, 128).iter().all(|p| *p == at), "{n}: it waits");
            let v = w.run(PAGE, 224);
            let near = (at / 227.0).round() * 227.0;
            assert!(rising(&v) || rising(&v.iter().rev().copied().collect::<Vec<_>>()), "{n}: {v:?}");
            assert_eq!(w.at(PAGE).0, near, "{n}: from {at}");
            w.assert_between_rows();
        }
        let mut w = style(40);
        w.drag(1000.0, 900.0, -20.0, 10);
        w.frame(1, vec![button(1000.0, 700.0, false)]);
        assert!(w.until_still() > 200.0);
        w.run(PAGE, 352);
        w.assert_between_rows();
        // The keys go straight to such a place, with the focused card in view.
        let mut w = style(40);
        w.y.zone = Zone::Grid;
        for row in 1..12 {
            w.frame(16, vec![key(egui::Key::ArrowDown)]);
            w.run(PAGE, 320);
            w.assert_between_rows();
            let r = w.y.thumb(row * 2);
            assert!(r.top() >= 80.0 && r.bottom() <= 1080.0, "{row}: {r}");
        }
        assert!(w.at(PAGE).0 > 0.0);
        w.run(PAGE, 400);
        w.assert_between_rows();
        w.frame(16, vec![key(egui::Key::PageUp)]);
        w.run(PAGE, 1504);
        w.assert_between_rows();
        let r = w.y.thumb(w.y.focus_of(&Sec::Home));
        assert!(r.top() >= 80.0 && r.bottom() <= 1080.0, "{r}");
    }

    /// REQ-YT-182 (4): at the end the last row is whole, and it stays there.
    #[test]
    fn the_end_of_the_home_shows_the_last_row() {
        let mut w = style(40);
        w.notches(60);
        w.until_still();
        let at = w.at(PAGE);
        w.run(PAGE, 800);
        assert_eq!(w.at(PAGE), at);
        assert_eq!(w.y.thumb(39).bottom(), 1080.0 - END_H, "over 沒有更多影片");
        // While there is more: `End` puts the last loaded row at the lower edge.
        w.y.secs.get_mut(&Sec::Home).unwrap().more = true;
        w.frame(16, vec![key(egui::Key::Home)]);
        w.run(PAGE, 2000);
        w.frame(16, vec![key(egui::Key::End)]);
        w.run(PAGE, 2000);
        assert_eq!(w.y.thumb(39).bottom(), 1080.0);
    }

    /// REQ-YT-182 (5), (6), (c): nothing moves under the hand; a notch on the way to a row stops it
    /// where it is and counts from there.
    #[test]
    fn the_hand_and_the_wheel_win_over_the_rows() {
        let mut w = style(40);
        w.drag(1000.0, 900.0, -10.0, 30);
        assert_eq!(w.at(PAGE), (300.0, 300.0));
        assert!(w.run(PAGE, 800).iter().all(|p| *p == 300.0), "held");
        w.frame(16, vec![button(1000.0, 600.0, false)]);
        w.run(PAGE, 352);
        assert_eq!(w.at(PAGE).0, 227.0);
        // The fingers rest on the touchpad (less than its 100 ms without an event).
        w.frame(16, vec![wheel(MouseWheelUnit::Point, TouchPhase::Start, 0.0)]);
        for _ in 0..30 {
            w.frame(16, vec![wheel(MouseWheelUnit::Point, TouchPhase::Move, -2.0)]);
        }
        assert_eq!(w.at(PAGE), (287.0, 287.0));
        w.frame(200, vec![]);
        w.run(PAGE, 800);
        w.assert_between_rows();

        let mut w = style(40);
        w.notches(1);
        w.until_still();
        w.run(PAGE, 240);
        let (at, to) = w.at(PAGE);
        assert!(at > 120.0 && at < to, "on the way: {at} {to}");
        w.frame(1, vec![notch(1.0)]);
        let (now, to) = w.at(PAGE);
        assert!((now - at).abs() < 12.0 && (to - (now - 120.0)).abs() < 12.0, "{at}: {now} {to}");
        w.until_still();
        w.run(PAGE, 352);
        w.assert_between_rows();
        // A press on the way stops it as well.
        let mut w = style(40);
        w.notches(1);
        w.until_still();
        w.run(PAGE, 240);
        w.frame(1, vec![button(1000.0, 600.0, true)]);
        assert!(w.at(PAGE).0 == w.at(PAGE).1 && w.at(PAGE).0 < 227.0);
    }

    /// Leave the tab: the home is at `to` at once, and nothing moves in the second after the way
    /// back.
    fn assert_left_at(w: &mut Win, to: f32) {
        w.y.leave();
        assert_eq!(w.at(0), (to, to));
        assert!(!w.y.secs[&Sec::Home].scroll.unsettled());
        let v = w.run(0, 1008);
        assert!(v.iter().all(|p| *p == to), "{to}: {v:?}");
    }

    /// REQ-YT-112 (e): the home left during a wheel movement or on the way to a row is between two
    /// rows at once; one that rests there stays.
    #[test]
    fn yscroll_leave_rests_between_two_rows() {
        let home = || pages().remove(0).1;
        // One notch, on its way.
        let mut w = home();
        w.frame(16, vec![moved(700.0, 400.0), notch(-1.0)]);
        while w.at(0).0 < 50.0 {
            w.frame(16, vec![]);
        }
        let (at, to) = w.at(0);
        assert!(at < to && w.y.secs[&Sec::Home].scroll.unsettled(), "{at} {to}");
        assert_left_at(&mut w, 0.0);
        // On the way from 10 to 0.
        let mut w = home();
        w.drag(700.0, 600.0, -10.0, 1);
        w.frame(200, vec![button(700.0, 590.0, false)]);
        assert_eq!(w.at(0), (10.0, 10.0));
        while w.at(0).0 == 10.0 {
            w.frame(16, vec![]);
        }
        let (at, to) = w.at(0);
        assert!(at > 0.0 && to == 0.0, "{at} {to}");
        assert_left_at(&mut w, 0.0);
        // At the first row after the top already.
        let row = grid_of("home").1;
        let mut w = home();
        w.y.secs.get_mut(&Sec::Home).unwrap().scroll.key_to(0, row, w.now);
        w.run(0, 800);
        assert_eq!(w.at(0), (row, row));
        assert_left_at(&mut w, row);
    }

    /// `docs/design/Y-BROWSE-PAGEKEYS.md` section 4: the home left during a page key is at the row
    /// the key goes to, also when a key leaves it. Another scroll input after the page key: the
    /// nearest row.
    #[test]
    fn yscroll_leave_during_a_page_key_goes_to_its_row() {
        let row = grid_of("home").1;
        let on_the_way = |k: egui::Key| {
            let mut w = pages().remove(0).1;
            w.y.zone = Zone::Grid;
            if matches!(k, egui::Key::Home | egui::Key::PageUp) {
                w.y.secs.get_mut(&Sec::Home).unwrap().scroll.key_to(0, 3.0 * row, w.now);
                w.run(0, 800);
            }
            let from = w.at(0).0;
            w.frame(16, vec![moved(700.0, 400.0), key(k)]);
            let to = w.at(0).1;
            // Still nearer to the start than to the first row on the way.
            while (w.at(0).0 - from).abs() < 20.0 {
                w.frame(16, vec![]);
            }
            let at = w.at(0).0;
            assert!(rest(&w, at) != to && at != to, "{k:?}: {from} {at} {to}");
            (w, to)
        };
        for k in [egui::Key::PageDown, egui::Key::PageUp, egui::Key::Home, egui::Key::End] {
            let (mut w, to) = on_the_way(k);
            match k {
                egui::Key::PageDown => assert_eq!(to, 3.0 * row),
                egui::Key::End => assert!(to > 3.0 * row),
                _ => assert_eq!(to, 0.0),
            }
            assert_left_at(&mut w, to);
        }
        // `Enter` stops the movement and opens the card in the same frame.
        let (mut w, to) = on_the_way(egui::Key::PageDown);
        w.frame(16, vec![key(egui::Key::Enter)]);
        assert!(w.y.take_play().is_some());
        assert_eq!(w.at(0), (to, to));
        // A key that does not leave the page: it stops there and goes to the nearest row.
        let (mut w, _) = on_the_way(egui::Key::PageDown);
        w.frame(1, vec![key(egui::Key::A)]);
        let at = w.at(0).0;
        assert_eq!(w.at(0).1, at);
        w.frame(16, vec![]);
        let near = rest(&w, at);
        assert_left_at(&mut w, near);
        // The wheel takes over.
        let (mut w, _) = on_the_way(egui::Key::PageDown);
        w.frame(1, vec![notch(-1.0)]);
        let near = rest(&w, w.at(0).0);
        assert_left_at(&mut w, near);
    }

    /// `halt` of a movement by itself: only the animation runs (`touched` and `aligning` are off).
    /// At rest it changes nothing.
    #[test]
    fn yscroll_halt_while_the_animation_runs() {
        let now = Instant::now();
        let place = |s: &mut Scroll<1>, now| s.place(0, Rect::from_min_size(Pos2::ZERO, Vec2::new(100.0, 640.0)), 3000.0, now);
        let mut s: Scroll<1> = Scroll::new(["page"]);
        s.set_rows(190.0, 2300.0, now);
        place(&mut s, now);
        assert_eq!(s.page_key(0, PageKey::PageDown, 2300.0, now), (0.0, 570.0));
        place(&mut s, now + Duration::from_millis(100));
        let at = s.pos(0);
        assert!(at > 0.0 && at < 95.0 && !s.unsettled(), "{at}");
        s.halt();
        assert_eq!((s.pos(0), s.target(0), s.unsettled()), (570.0, 570.0, false));
        s.halt();
        place(&mut s, now + Duration::from_secs(1));
        assert_eq!((s.pos(0), s.target(0), s.unsettled()), (570.0, 570.0, false));
    }

    /// `End` with a target in the row of skeletons, between two stops: the page left on the way is
    /// where it comes to rest when it is not left.
    #[test]
    fn yscroll_halt_during_end_in_the_skeletons() {
        let (now, ctx) = (Instant::now(), egui::Context::default());
        let (end, max, old) = (2300.0, 2490.0, 2400.0);
        let place = |s: &mut Scroll<1>, now| s.place(0, Rect::from_min_size(Pos2::ZERO, Vec2::new(100.0, 640.0)), max + 640.0, now);
        // 100 ms after the key.
        let on_the_way = || {
            let mut s: Scroll<1> = Scroll::new(["page"]);
            s.set_rows(190.0, end, now);
            place(&mut s, now);
            s.key_to(0, old, now);
            assert_eq!(s.page_key(0, PageKey::End, end, now), (old, old));
            place(&mut s, now + Duration::from_millis(100));
            assert!(s.pos(0) > 0.0 && s.pos(0) < end && s.target(0) == old, "{}", s.pos(0));
            s
        };
        let mut left = on_the_way();
        let to = left.rest(old);
        assert!(to != old && to != left.rest(left.pos(0)), "{to}");
        left.halt();
        assert_eq!((left.pos(0), left.target(0), left.unsettled()), (to, to, false));
        // Not left: the movement, then the way to the row.
        let mut stays = on_the_way();
        let mut reached = false;
        for ms in (100..3000).step_by(16) {
            let t = now + Duration::from_millis(ms);
            place(&mut stays, t);
            stays.end_frame(&ctx, t);
            reached |= stays.pos(0) == old;
        }
        assert!(reached, "it was at the target of the key first");
        assert_eq!((stays.pos(0), stays.target(0), stays.unsettled()), (to, to, false));
    }

    /// Panes without rows stop where they are: the search results, and the chips of the home.
    #[test]
    fn yscroll_leave_stays_without_rows() {
        let mut w = pages().remove(1).1;
        w.frame(16, vec![moved(700.0, 400.0), notch(-1.0)]);
        w.run(0, 64);
        let (at, to) = w.at(0);
        assert!(at > 0.0 && at < to, "{at} {to}");
        w.y.leave();
        assert!(w.run(0, 1008).iter().all(|p| *p == at));

        let mut s: Scroll<2> = Scroll::new(["page", "chips"]);
        let now = Instant::now();
        s.set_rows(190.0, 900.0, now);
        let place = |s: &mut Scroll<2>, now| (0..2).for_each(|i| s.place(i, Rect::from_min_size(Pos2::ZERO, Vec2::new(100.0, 1000.0)), 2000.0, now));
        place(&mut s, now);
        s.key_to(1, 300.0, now);
        place(&mut s, now + Duration::from_millis(60));
        let at = s.pos(1);
        assert!(at > 0.0 && at < 300.0, "{at}");
        s.halt();
        place(&mut s, now + Duration::from_secs(1));
        assert_eq!((s.pos(0), s.pos(1), s.target(1)), (0.0, at, at));
    }

    /// REQ-YT-182 (7): as near up as down goes up; the ends of the page are places to rest too.
    #[test]
    fn a_tie_goes_up() {
        let mut s: Scroll<1> = Scroll::new(["page"]);
        let now = Instant::now();
        assert_eq!(s.rest(113.5), 113.5, "a page without rows");
        s.set_rows(227.0, 900.0, now);
        s.place(0, Rect::from_min_size(Pos2::ZERO, Vec2::new(100.0, 1000.0)), 2000.0, now);
        for (x, to) in [(113.5, 0.0), (113.0, 0.0), (114.0, 227.0), (340.5, 227.0), (960.0, 1000.0), (1000.0, 1000.0), (900.0, 900.0)] {
            assert_eq!(s.rest(x), to, "{x}");
        }
        // Another row height: the same row stays at the top.
        s.key_to(0, 454.0, now);
        let later = now + Duration::from_secs(1);
        s.set_rows(200.0, 900.0, later);
        s.place(0, Rect::from_min_size(Pos2::ZERO, Vec2::new(100.0, 1000.0)), 2000.0, later);
        assert!((s.pos(0) - 400.0).abs() < 0.1, "{}", s.pos(0));
    }

    /// REQ-YT-183 (1), (2), (4), (5): the circle is between the picture and the title; a card without
    /// the field has none and its text starts there; a next page has them too.
    #[test]
    fn channel_pictures_of_the_home_cards() {
        let mut w = style(12);
        {
            let cards = &mut w.y.secs.get_mut(&Sec::Home).unwrap().cards;
            (cards[0].title, cards[1].title, cards[1].avatar) = ("有頭像".into(), "沒有頭像".into(), None);
        }
        w.frame(16, vec![]);
        let (a, b) = (w.y.thumb(0), w.y.thumb(1));
        let (c, r) = *w.circles().iter().find(|(c, _)| c.y < 200.0).unwrap();
        assert_eq!((r, c.x - r), (18.0, a.right() + 22.0));
        assert!(c.x + r < w.text("有頭像").x);
        assert_eq!(w.text("沒有頭像").x - b.right(), c.x - r - a.right(), "no empty place");
        assert!(!w.circles().iter().any(|(c, _)| c.x > b.right() && c.y < 200.0));
        // The next page.
        let (mut y, _) = yt(None);
        assert!(y.cards_of(&Sec::Home)[11].avatar.is_none());
        y.request(Sec::Home, true);
        y.poll();
        assert!(y.cards_of(&Sec::Home)[12..].iter().all(|c| c.avatar.is_some()));
        // Only on the home.
        y.pick_nav(1);
        y.poll();
        y.secs.get_mut(&Sec::Subs).unwrap().cards[0].avatar = Some("x".into());
        assert!(Win::new(y).circles().is_empty());
    }

    /// REQ-YT-183 (3), (4) with the picture loader of the window: the only requests are the pictures
    /// of the answer, with no cookie; a 404 is asked for once and leaves the grey circle.
    #[test]
    fn channel_pictures_come_from_the_answer_only() {
        use crate::poster::{Config, Key as PicKey, Posters, State};
        use std::hash::{Hash, Hasher};
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let seen: Arc<Mutex<Vec<String>>> = Arc::default();
        let log = seen.clone();
        std::thread::spawn(move || {
            for c in listener.incoming() {
                let Ok(mut c) = c else { return };
                let (mut head, mut buf) = (Vec::new(), [0u8; 2048]);
                while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                    match c.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => head.extend_from_slice(&buf[..n]),
                    }
                }
                log.lock().unwrap().push(String::from_utf8_lossy(&head).to_lowercase());
                let _ = c.write_all(b"HTTP/1.1 404 X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            }
        });
        let (mut y, spy) = yt(None);
        let s = y.secs.get_mut(&Sec::Home).unwrap();
        s.cards.truncate(2);
        s.next = None;
        for (i, c) in s.cards.iter_mut().enumerate() {
            (c.thumbnail, c.avatar) = (format!("{base}/thumb{i}"), Some(format!("{base}/avatar{i}")));
        }
        let dir = tmp("avatars");
        let posters = Posters::new(Config { cache_dir: dir.clone(), allow_http: true, retry_delay: Duration::from_millis(1), ..Config::default() });
        let ctx = egui::Context::default();
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1920.0, 1080.0));
        let frame = |y: &mut Yt| {
            let mut failed = 0;
            let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
                y.draw(ui, screen, Instant::now(), &mut |_, id, url| {
                    let mut h = std::hash::DefaultHasher::new();
                    id.hash(&mut h);
                    failed += u32::from(matches!(posters.get(PicKey { video_id: h.finish(), width: 0, height: 0 }, url), State::Failed));
                    None
                })
            });
            out.textures_delta.clear();
            let circles = out.shapes.iter().filter(|s| matches!(&s.shape, egui::Shape::Circle(c) if c.radius == 18.0 && c.fill == st::THUMB_BG)).count();
            (failed, circles, y.thumb(0), y.thumb(1))
        };
        let first = frame(&mut y);
        assert_eq!(first.1, 2, "the circle before the picture");
        let t0 = Instant::now();
        let mut last = first;
        while last.0 < 4 && t0.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(5));
            last = frame(&mut y);
        }
        assert_eq!(last, (4, 2, first.2, first.3), "the same layout after the 404");
        frame(&mut y);
        let seen = seen.lock().unwrap();
        let mut paths: Vec<&str> = seen.iter().filter_map(|h| h.lines().next()?.split(' ').nth(1)).collect();
        paths.sort_unstable();
        assert_eq!(paths, ["/avatar0", "/avatar1", "/thumb0", "/thumb1"]);
        assert!(seen.iter().all(|h| h.starts_with("get ") && !h.contains("cookie:")), "{seen:?}");
        assert_eq!(spy.calls(), ["home"], "no request to the service for them");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A channel with 2 tabs. Every playlists page but the one at `list_at` has no playlist, as one
    /// with podcasts only; `fail`: the next pages fail.
    struct Filtered {
        list_at: usize,
        fail: bool,
        asked: Mutex<Vec<String>>,
    }

    /// Pages with members-only cards. The ids that start with `m` are for members.
    struct Members {
        mode: MembersOnly,
        first: Vec<&'static str>,
        /// The page `more` gives, when there is one. It has a next page (the same cards again)
        /// when all its cards are for members.
        more: Option<Vec<&'static str>>,
        asked: Mutex<Vec<&'static str>>,
    }

    impl Members {
        fn page(&self, ids: &[&str], next: bool) -> Page {
            let of = |id: &&str| YtCard { video_id: id.to_string(), title: id.to_string(), members_only: id.starts_with('m'), ..Pages::page(1, None).cards[0].clone() };
            Page { cards: ids.iter().map(of).collect(), next: next.then(|| Continuation { kind: YcKind::Browse, token: "t".into() }), ..Pages::page(0, None) }
        }
        fn open(mode: MembersOnly, first: Vec<&'static str>, more: Option<Vec<&'static str>>, sec: Sec) -> (Yt, Arc<Members>) {
            let src = Arc::new(Members { mode, first, more, asked: Mutex::default() });
            let mut y = Yt::new(src.clone(), Arc::new(|| {})).sync();
            y.show(sec);
            y.poll();
            (y, src)
        }
    }

    impl YtSource for Members {
        fn members_only(&self) -> MembersOnly {
            self.mode
        }
        fn home(&self) -> Res<Page> {
            self.asked.lock().unwrap().push("page");
            Ok(self.page(&self.first, self.more.is_some()))
        }
        fn subscriptions(&self) -> Res<Page> {
            self.home()
        }
        fn playlists(&self) -> Res<Vec<YtPlaylist>> {
            Ok(Vec::new())
        }
        fn playlist(&self, _: &str) -> Res<Page> {
            self.home()
        }
        fn search(&self, _: &str) -> Res<Page> {
            self.home()
        }
        fn more(&self, _: &Continuation) -> Res<Page> {
            let mut asked = self.asked.lock().unwrap();
            asked.push("more");
            let ids = self.more.as_ref().unwrap();
            let mut page = self.page(ids, ids.iter().all(|id| id.starts_with('m')));
            // A token of its own: the same one again also ends the search.
            page.next.iter_mut().for_each(|n| n.token = format!("t{}", asked.len()));
            Ok(page)
        }
        fn watch(&self, _: &str) -> Res<WatchData> {
            let related = self.page(&self.first, false).cards;
            Ok(WatchData { description: String::new(), chapters: Vec::new(), related, comments: None, playlist: None })
        }
    }

    /// REQ-YT-192 (1), and the choice of REQ-YT-191: a change shows the loaded cards again in
    /// their order and sends no request.
    #[test]
    fn members_only_cards_are_hidden_and_come_back_without_a_request() {
        let (mut y, src) = Members::open(MembersOnly::Hide, vec!["a", "m1", "b"], None, Sec::Home);
        assert_eq!(ids(&y, &Sec::Home), ["a", "b"]);
        y.secs.get_mut(&Sec::Home).unwrap().focus = 1;
        y.set_members_only(MembersOnly::Dim);
        assert_eq!((ids(&y, &Sec::Home), y.focus_of(&Sec::Home)), (vec!["a".to_string(), "m1".into(), "b".into()], 2));
        y.set_members_only(MembersOnly::Hide);
        assert_eq!((ids(&y, &Sec::Home), y.focus_of(&Sec::Home)), (vec!["a".to_string(), "b".into()], 1));
        assert_eq!(*src.asked.lock().unwrap(), ["page"]);
        // The saved choice is used from the start.
        assert_eq!(ids(&Members::open(MembersOnly::Dim, vec!["a", "m1"], None, Sec::Home).0, &Sec::Home), ["a", "m1"]);
    }

    /// The fake has the default choice, whatever the settings file of the user says, and the one
    /// that the caller gives.
    #[test]
    fn the_fake_does_not_read_the_settings_file() {
        let fake = || FakeYt::load(&fixtures()).unwrap().with_state(None);
        let shows_members = |f: FakeYt| {
            let mut y = Yt::new(Arc::new(f), Arc::new(|| {})).sync();
            y.enter();
            y.poll();
            (y.members_only(), y.cards_of(&Sec::Home).iter().any(|c| c.members_only))
        };
        assert_eq!(shows_members(fake()), (MembersOnly::Hide, false));
        assert_eq!(shows_members(fake().with_members_only(MembersOnly::Dim)), (MembersOnly::Dim, true));
    }

    /// REQ-YT-192 (2): a row of 12 members-only videos leaves no title and no gap: the page is
    /// drawn as the one without the row.
    #[test]
    fn a_row_of_members_only_videos_is_not_shown() {
        const ROW: [&str; 12] = ["m1", "m2", "m3", "m4", "m5", "m6", "m7", "m8", "m9", "m10", "m11", "m12"];
        let with_row = || [&["a", "b"][..], &ROW, &["c"]].concat();
        let (mut y, _) = Members::open(MembersOnly::Hide, with_row(), None, Sec::Home);
        assert_eq!(ids(&y, &Sec::Home), ["a", "b", "c"]);
        let (mut without, _) = Members::open(MembersOnly::Hide, vec!["a", "b", "c"], None, Sec::Home);
        let drawn = texts(&mut y);
        assert_eq!(drawn, texts(&mut without));
        assert!(drawn.0.iter().any(|(t, _)| t == "c"));
        // The row is drawn when it is not hidden.
        let (mut dim, _) = Members::open(MembersOnly::Dim, with_row(), None, Sec::Home);
        assert!(texts(&mut dim).0.iter().any(|(t, _)| t == "m1"));
    }

    /// REQ-YT-192: 3 next pages with members-only cards only end the search for a card that is
    /// shown. There is no request for a 4th one.
    #[test]
    fn autoload_ends_after_three_pages_of_members_only_videos() {
        let (mut y, src) = Members::open(MembersOnly::Hide, vec!["m1"], Some(vec!["m2", "m3"]), Sec::Home);
        y.poll();
        assert_eq!(*src.asked.lock().unwrap(), ["page", "more", "more", "more"]);
        assert_eq!(y.logs.iter().filter(|l| l.contains(" autoload page=")).count(), 3, "{:?}", y.logs);
        assert_eq!((y.load_of(&Sec::Home), y.cards_of(&Sec::Home).len()), (Some(Load::Ready), 0));
    }

    /// The recommended videos of the watch page follow the same rule, and so does the next video.
    #[test]
    fn members_only_related_videos_are_hidden() {
        let (mut y, _) = Members::open(MembersOnly::Hide, vec!["a", "m1", "b"], None, Sec::Home);
        y.open_page(0);
        y.poll();
        let related = |y: &Yt| y.watch.as_ref().unwrap().data.as_ref().unwrap().related.iter().map(|c| c.video_id.clone()).collect::<Vec<_>>();
        assert_eq!(related(&y), ["a", "b"]);
        y.set_members_only(MembersOnly::Dim);
        assert_eq!(related(&y), ["a", "m1", "b"]);
    }

    /// A watch page that opens after the choice changed has the new choice, also when the source
    /// still gives the old one (`browse --fake`): from a card, from
    /// the video before and from a recommended video.
    #[test]
    fn a_new_watch_page_has_the_changed_members_only_choice() {
        let related = |w: Option<&watch::Watch>| w.unwrap().data.as_ref().unwrap().related.iter().map(|c| c.video_id.clone()).collect::<Vec<_>>();
        for (from, to, want) in [(MembersOnly::Hide, MembersOnly::Dim, vec!["a", "m1", "b"]), (MembersOnly::Dim, MembersOnly::Hide, vec!["a", "b"])] {
            let open = || {
                let (mut y, _) = Members::open(from, vec!["a", "m1", "b"], None, Sec::Home);
                y.set_members_only(to);
                y
            };
            let mut y = open();
            y.open_page(want.len() - 1);
            y.poll();
            assert_eq!(y.watch.as_ref().unwrap().card.video_id, "b");
            assert_eq!(related(y.watch.as_ref()), want);
            assert!(y.step_video(true));
            y.poll();
            assert_eq!(y.watch.as_ref().unwrap().card.video_id, "a");
            assert_eq!(related(y.watch.as_ref()), want);
            // A recommended video.
            let out = y.watch.as_mut().unwrap().activate(watch::Item::Related(want.len() - 1));
            y.apply_watch(out);
            y.poll();
            assert_eq!(y.watch.as_ref().unwrap().card.video_id, "b");
            assert_eq!(related(y.watch.as_ref()), want);
            // The video plays over the page.
            let mut y = open();
            y.activate(0);
            y.poll();
            y.kept.as_mut().unwrap().poll();
            assert_eq!(related(y.kept.as_ref()), want);
        }
    }

    /// REQ-YT-193 (b), (d): a click (`activate`) or `Enter` on a members-only card asks for nothing
    /// and opens nothing. The card for everyone next to it plays.
    #[test]
    fn a_members_only_card_is_blocked() {
        let blocked = |y: &mut Yt, id: &str| {
            let line = format!("[youtube] members-only blocked id={id}");
            y.take_blocked() && !y.take_blocked() && std::mem::take(&mut y.logs).iter().filter(|l| **l == line).count() == 1
        };
        for sec in [Sec::Home, Sec::Subs, Sec::Playlist("PLx".into())] {
            let (mut y, src) = Members::open(MembersOnly::Dim, vec!["m1", "a"], None, sec);
            y.activate(0);
            assert!(blocked(&mut y, "m1"));
            y.zone = Zone::Grid;
            y.key(Key::Enter);
            assert!(blocked(&mut y, "m1"));
            assert!(!y.wants_play() && y.watch.is_none() && y.kept.is_none() && y.opened.is_none());
            assert_eq!(*src.asked.lock().unwrap(), ["page"]);
            y.activate(1);
            assert!(!y.take_blocked() && y.wants_play());
        }
    }

    /// REQ-YT-193 (b) in the recommended videos: the watch page stays, and `Shift`+`N` goes on to
    /// the first video for everyone.
    #[test]
    fn a_members_only_related_video_is_blocked_and_skipped() {
        let (mut y, _) = Members::open(MembersOnly::Dim, vec!["a", "m1", "b"], None, Sec::Home);
        y.open_page(0);
        y.poll();
        let out = y.watch.as_mut().unwrap().activate(watch::Item::Related(1));
        y.apply_watch(out);
        assert!(y.take_blocked() && !y.wants_play());
        assert_eq!(y.watch.as_ref().unwrap().card.video_id, "a");
        let (mut y, _) = Members::open(MembersOnly::Dim, vec!["m1", "b"], None, Sec::Home);
        y.open_page(1);
        y.poll();
        assert_eq!(y.watch.unwrap().step(true).map(|w| w.card.video_id).as_deref(), Some("b"));
    }

    /// REQ-YT-192 (3): a playlist with only members-only videos says so. With a next page that has
    /// a video for everyone, that page is asked for and its video is shown.
    #[test]
    fn a_playlist_of_members_only_videos_has_its_text() {
        let list = || Sec::Playlist("PLx".into());
        let (mut y, _) = Members::open(MembersOnly::Hide, vec!["m1"; 63], None, list());
        assert_eq!((y.cards_of(&list()).len(), y.status()), (0, Some(("這個播放清單只有會員專屬影片", ""))));
        y.set_members_only(MembersOnly::Dim);
        assert_eq!((y.cards_of(&list()).len(), y.status()), (63, None));
        let (y, src) = Members::open(MembersOnly::Hide, vec!["m1", "m2"], Some(vec!["m3", "a"]), list());
        assert_eq!((ids(&y, &list()), y.status()), (vec!["a".to_string()], None));
        assert_eq!(*src.asked.lock().unwrap(), ["page", "more"]);
        // An empty playlist keeps its own text.
        assert_eq!(Members::open(MembersOnly::Hide, Vec::new(), None, list()).0.status(), Some((EMPTY_FEED, EMPTY_HINT)));
    }

    impl Filtered {
        fn lists(&self, n: usize) -> ListPage {
            let lists = if n == self.list_at { vec![YtPlaylist { id: "PLfake1".into(), title: "x".into(), count: None, thumbnail: None }] } else { Vec::new() };
            ListPage { lists, next: (n != self.list_at).then(|| Continuation { kind: YcKind::Browse, token: format!("p{}", n + 1) }) }
        }
    }

    impl YtSource for Filtered {
        fn home(&self) -> Res<Page> {
            Ok(Pages::page(1, None))
        }
        fn subscriptions(&self) -> Res<Page> {
            self.home()
        }
        fn playlists(&self) -> Res<Vec<YtPlaylist>> {
            Ok(Vec::new())
        }
        fn playlist(&self, _: &str) -> Res<Page> {
            self.home()
        }
        fn search(&self, _: &str) -> Res<Page> {
            self.home()
        }
        fn channel(&self, id: &str) -> Res<yc::ChannelInfo> {
            let tab = |kind: yc::ChannelTabKind| yc::ChannelTab { kind, title: kind.path().into(), browse_id: id.into(), params: "x".into() };
            Ok(yc::ChannelInfo { name: None, avatar: None, handle: None, facts: Vec::new(), subscribed: false, tabs: vec![tab(yc::ChannelTabKind::Videos), tab(yc::ChannelTabKind::Playlists)] })
        }
        fn channel_videos(&self, _: &yc::ChannelTab) -> Res<Page> {
            Ok(Pages::page(2, Some("v2")))
        }
        fn more(&self, next: &Continuation) -> Res<Page> {
            self.asked.lock().unwrap().push(next.token.clone());
            Ok(Pages::page(3, None))
        }
        fn channel_playlists(&self, _: &yc::ChannelTab) -> Res<ListPage> {
            Ok(self.lists(1))
        }
        fn more_playlists(&self, next: &Continuation) -> Res<ListPage> {
            self.asked.lock().unwrap().push(next.token.clone());
            if self.fail { Err(Error::Network) } else { Ok(self.lists(next.token[1..].parse().unwrap())) }
        }
    }

    /// The channel page of `Filtered` with its videos tab.
    fn filtered(list_at: usize, fail: bool) -> (Yt, Arc<Filtered>) {
        let src = Arc::new(Filtered { list_at, fail, asked: Mutex::default() });
        let mut y = Yt::new(src.clone(), Arc::new(|| {})).sync();
        y.open_channel("UCfake1".into(), "x".into(), "card");
        y.poll();
        assert_eq!(y.cards_of(&y.cur).len(), 2);
        (y, src)
    }

    /// The next page of the videos is on its way, the user goes to the playlists and back: its
    /// late answer is dropped, so the cards of the page asked for again are there once.
    #[test]
    fn a_late_next_page_is_not_added_twice_after_a_tab_change() {
        let (mut y, src) = filtered(1, false);
        y.request(y.cur.clone(), true);
        y.pick_tab(1);
        y.pick_tab(0);
        y.request(y.cur.clone(), true);
        y.poll();
        assert_eq!(*src.asked.lock().unwrap(), ["v2", "v2"]);
        assert_eq!(y.cards_of(&y.cur).len(), 2 + 3);
        // The late answers of the videos and of the playlists tab that was left.
        assert_eq!(y.logs.iter().filter(|l| l.contains("reply dropped page=channel")).count(), 2, "{:?}", y.logs);
    }

    /// REQ-YT-172: the first page has podcasts only and a token, the second one a playlist.
    #[test]
    fn a_tab_without_a_shown_item_loads_the_next_page() {
        let (mut y, src) = filtered(2, false);
        y.zone = Zone::Head(Head::Tab(1));
        y.pick_tab(1);
        y.poll();
        assert_eq!((y.lists_of(&y.cur).len(), y.status()), (1, None));
        assert_eq!(*src.asked.lock().unwrap(), ["p2"]);
        assert_eq!(y.zone, Zone::Head(Head::Tab(1)));
        assert_eq!(y.logs.iter().filter(|l| l.contains("autoload")).collect::<Vec<_>>(), ["youtube channel tab=playlists autoload page=2"]);
    }

    /// REQ-YT-172: 3 next pages without a playlist end it. Until then the page is loading.
    #[test]
    fn autoload_ends_after_three_pages_and_shows_a_failure() {
        let (mut y, src) = filtered(9, false);
        y.zone = Zone::Head(Head::Tab(1));
        y.pick_tab(1);
        assert_eq!(y.status(), Some((LOADING, "")));
        y.poll();
        assert_eq!(*src.asked.lock().unwrap(), ["p2", "p3", "p4"]);
        assert_eq!((y.status(), y.zone), (Some((EMPTY_LISTS, "")), Zone::Head(Head::Tab(1))));
        assert_eq!(y.logs.iter().filter(|l| l.contains(" autoload page=")).count(), 3);
        // A page that fails is no empty tab: the error is shown, and F5 loads the tab again.
        let (mut y, src) = filtered(2, true);
        y.pick_tab(1);
        y.poll();
        assert_eq!(y.load_of(&y.cur), Some(Load::Failed(Fail::Network)));
        y.retry();
        y.poll();
        assert_eq!(*src.asked.lock().unwrap(), ["p2", "p2"]);
    }
}
