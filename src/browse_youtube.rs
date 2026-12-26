//! The YouTube pages of the browse window (Y-UI, REQ-YT-060 to 065, lead decision 199,
//! `docs/design/Y-UI.md`).
//!
//! - YouTube is a tab of the top bar of its own (`browse_home::Nav::YouTube`). It is not one of
//!   the services of the home page: the home sections, the pages 節目 / 電影 / 我的清單 and the
//!   search of the top bar never ask it (REQ-YT-060). The tab is in the bar only when the window
//!   has a `YtSource` (`browse::Options::youtube`): not on Windows.
//! - The page: a left list of 3 items (首頁, 訂閱, 播放清單) and the main area. 首頁 and 訂閱 are
//!   grids of video cards, 播放清單 is a grid of playlists, a playlist is a grid of its videos,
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
}

impl YtCard {
    /// The progress fields of the service, for `youtube_resume`.
    pub fn served(&self) -> Served {
        Served { resume_secs: self.resume_secs, progress_pct: self.progress_pct, length_secs: self.length_secs }
    }
}

impl From<yc::Card> for YtCard {
    fn from(c: yc::Card) -> YtCard {
        let some = |t: String| Some(t).filter(|t| !t.is_empty());
        YtCard { video_id: c.video_id, title: c.title, channel: c.channel, channel_id: c.channel_id, length_secs: c.length_secs, thumbnail: c.thumbnail, views: some(c.views), published: some(c.published), summary: None, resume_secs: c.resume_secs, progress_pct: c.progress_pct }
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
}

impl From<yc::CardPage> for Page {
    fn from(p: yc::CardPage) -> Page {
        Page { cards: p.cards.into_iter().map(YtCard::from).collect(), next: p.next, history_off: p.history_off, logged_out: p.logged_out, nudge: p.nudge, chips: p.chips }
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
/// whose refresh failed (REQ-YT-094) is not used either, until the file has other text.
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
        let cookie = self.cookie_text().filter(|c| !crate::youtube_login::is_dead(c));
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
        let from = yc::CardPage { cards: Vec::new(), next: Some(next.clone()), history_off: false, logged_out: false, nudge: false, chips: Vec::new() };
        Ok(cat.next_page(&from)?.map(Page::from).unwrap_or(Page { cards: Vec::new(), next: None, history_off: false, logged_out: false, nudge: false, chips: Vec::new() }))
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
/// and `views`, `published`, `summary` when the answer has them. A card without `id`, `title` or
/// `thumbnail` is dropped; a file whose cards are all dropped is a changed protocol.
///
/// `youtube-watch-<id>.json` (or `-default`) can also have the fields of `yc::WatchMeta`: `views`,
/// `date`, `relative_date`, `tags` (texts with `#`), `avatar`, `subscribers`, `subscribed`,
/// `comment_count`, `comment_sorts` (`[{"title", "token", "selected"}, ...]`), and `thumbnail` in a
/// chapter. A comment of `youtube-comments-<token>.json` can have `avatar`, `by_channel`, `pinned`.
pub struct FakeYt {
    dir: PathBuf,
    state: Option<String>,
}

impl FakeYt {
    /// None: the directory has no `youtube-home.json` (the window has no YouTube tab).
    pub fn load(dir: &Path) -> Option<FakeYt> {
        dir.join(FAKE_HOME).is_file().then(|| FakeYt { dir: dir.to_path_buf(), state: std::env::var(FAKE_STATE_ENV).ok().filter(|s| !s.is_empty()) })
    }

    pub fn with_state(mut self, state: Option<&str>) -> FakeYt {
        self.state = state.map(str::to_string);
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
            return Ok(Page { cards: Vec::new(), next: None, history_off: false, logged_out: false, nudge: false, chips: Vec::new() });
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
        Ok(Page { cards, next, history_off: false, logged_out: false, nudge: false, chips: Vec::new() })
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
    /// `youtube-cookies.txt` of the fake directory: touch it to log in again.
    fn login_file(&self) -> Option<PathBuf> {
        Some(self.dir.join("youtube-cookies.txt"))
    }
    /// The states `nudge` (no card) and `nudge-cards` (the cards of the file) show the text of
    /// REQ-YT-095.
    fn home(&self) -> Res<Page> {
        match self.state.as_deref() {
            Some("nudge") => Ok(Page { cards: Vec::new(), next: None, history_off: false, logged_out: false, nudge: true, chips: Vec::new() }),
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
            let items = p.get("items")?.as_array()?.iter().filter_map(|i| Some(yc::PlaylistItem { video_id: i.get("id")?.as_str()?.to_string(), title: i.get("title").and_then(|t| t.as_str()).unwrap_or_default().to_string(), channel: String::new() })).collect();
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
    /// The position of the page: 1 pane, `page` (Y-SCROLL-PARITY).
    scroll: Scroll<1>,
    /// The focused item comes into view at the next draw.
    reveal: bool,
    /// The page keys for the next draw, which knows the height of the page.
    page_keys: Vec<PageKey>,
    /// `step=skeleton` was logged for this request (REQ-YT-101).
    skeleton_logged: bool,
    /// The chip bar of the home (REQ-YT-130 to 132). Empty: no bar.
    chips: Vec<yc::Chip>,
    /// The selected chip, and the one with the keyboard focus (`Zone::Chips`).
    chip: usize,
    chip_focus: usize,
    /// The chip with the focus comes into view at the next draw.
    chip_reveal: bool,
}

impl SecState {
    fn new(rev: u64) -> SecState {
        SecState { load: Load::Loading, rev, cards: Vec::new(), lists: Vec::new(), next: None, answered: Vec::new(), history_off: false, nudge: false, more: false, more_failed: false, empty_pages: 0, focus: 0, scroll: Scroll::new(["page"]), reveal: false, page_keys: Vec::new(), skeleton_logged: false, chips: Vec::new(), chip: 0, chip_focus: 0, chip_reveal: false }
    }

    /// The cards go and the page loads again as `rev`: the chip bar, its selection and its
    /// position stay (REQ-YT-131).
    fn restart(&mut self, rev: u64) {
        let old = std::mem::replace(self, SecState::new(rev));
        (self.chips, self.chip, self.chip_focus, self.chip_reveal) = (old.chips, old.chip, old.chip_focus, old.chip_reveal);
        self.scroll.take_strip(old.scroll);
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

    /// The items: a page has cards or playlists, never both.
    fn len(&self) -> usize {
        self.cards.len() + self.lists.len()
    }
}

/// Where the keyboard focus is (the top bar is the model's: `Focus::Nav`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    /// An item of the left list.
    Nav(usize),
    /// An item of the main area (`SecState::focus`).
    Grid,
    /// A chip above the cards of the home (`SecState::chip_focus`).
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
    /// Its watch page while it is not shown (a card was played, or the user left the page): it says
    /// which video is next. It asks for no comments.
    kept: Option<Watch>,
    /// The pictures of the cards of the last draw, by index: where the play overlay grows from.
    thumbs: Vec<(usize, Rect)>,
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
        Yt { source, wake, tx, rx, cur: Sec::Home, secs: HashMap::new(), back: Vec::new(), zone: Zone::Nav(0), rev: 0, editing: false, query: String::new(), view: Vec2::new(1000.0, 600.0), logs: Vec::new(), opened: None, watch: None, layers: Vec::new(), playing: None, positions: Positions::default(), kept: None, thumbs: Vec::new(), from: None, layout_line: None, bar_focus: false, keyed: false, threads: true, login_file, login_watch: None, refresh_started: false, login_notice: false, first_card_page: None, rtx, rrx }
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

    /// The shown page has a chip bar.
    fn has_chips(&self) -> bool {
        self.secs.get(&self.cur).is_some_and(|s| !s.chips.is_empty())
    }

    /// The keyboard goes to the selected chip.
    fn focus_chips(&mut self) {
        if let Some(s) = self.secs.get_mut(&self.cur) {
            s.chip_focus = s.chip;
            s.chip_reveal = true;
            self.zone = Zone::Chips;
        }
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
                    let stop = s.take_next(p.cards.is_empty(), p.next.clone()).map(|why| format!(" stop={why}")).unwrap_or_default();
                    line = format!("youtube reply page={} more=true cards={} next={}{stop}", r.sec.name(), p.cards.len(), s.next.is_some());
                    s.cards.extend(p.cards);
                }
                Ok(Data::Page(p)) => {
                    s.load = Load::Ready;
                    s.next = p.next;
                    s.history_off = p.history_off;
                    s.nudge = p.nudge;
                    nudge |= p.nudge && r.sec == Sec::Home;
                    logged_out |= p.logged_out;
                    line = format!("youtube reply page={} cards={} next={}", r.sec.name(), p.cards.len(), s.next.is_some());
                    s.cards = p.cards;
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

    /// A tab of a channel page without an item that is shown, but with a next page: ask for it, and
    /// the page stays `Loading` until an item comes (REQ-YT-172). `take_next` ends it after
    /// `MAX_EMPTY_PAGES` next pages.
    fn autoload(&mut self, sec: Sec) {
        let Some(tab) = self.layers.iter().find(|l| Sec::Channel(l.id) == sec).and_then(|l| l.channel.shown_tab()).map(|t| t.kind.path()) else { return };
        let Some(s) = self.secs.get_mut(&sec).filter(|s| s.load == Load::Ready && s.len() == 0 && s.next.is_some()) else { return };
        s.load = Load::Loading;
        // The first page is page 1.
        let page = s.empty_pages + 2;
        self.log(format!("youtube channel tab={tab} autoload page={page}"));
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
                if let Some(s) = self.secs.get_mut(&self.cur).filter(|s| s.load == Load::Ready && s.len() > 0) {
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
            if let Some(s) = self.secs.get_mut(&self.cur).filter(|s| s.load == Load::Ready && s.len() > 0) {
                s.page_keys.push(p);
                self.zone = Zone::Grid;
            }
            return KeyOut::None;
        }
        match self.zone {
            Zone::Nav(i) => match k {
                Key::Up if i == 0 => return KeyOut::Bar,
                Key::Up => self.zone = Zone::Nav(i - 1),
                Key::Down => self.zone = Zone::Nav((i + 1).min(NAV.len() - 1)),
                Key::Enter => self.pick_nav(i),
                Key::Right => {
                    // Only onto a page that has an item to stand on.
                    if self.secs.get(&self.cur).is_some_and(|s| s.load == Load::Ready && s.len() > 0) {
                        self.zone = Zone::Grid;
                    } else if self.has_chips() {
                        self.focus_chips();
                    }
                }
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

    /// A key on the chip bar (REQ-YT-132).
    fn chip_key(&mut self, k: Key) -> KeyOut {
        let cols = self.cols();
        let Some(s) = self.secs.get_mut(&self.cur) else { return KeyOut::None };
        let at = s.chip_focus.min(s.chips.len() - 1);
        match k {
            Key::Up => return KeyOut::Bar,
            Key::Left if at == 0 => self.zone = Zone::Nav(self.nav_index().unwrap_or(0)),
            Key::Left | Key::Right => {
                s.chip_focus = if k == Key::Left { at - 1 } else { (at + 1).min(s.chips.len() - 1) };
                s.chip_reveal = true;
            }
            Key::Down if s.load == Load::Ready && !s.cards.is_empty() => {
                if s.focus >= cols {
                    s.focus = 0;
                }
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
        let n = s.len();
        let at = s.focus.min(n.saturating_sub(1));
        match k {
            Key::Left if at % cols == 0 => {
                if cur != Sec::Search {
                    self.zone = Zone::Nav(nav_i);
                }
            }
            Key::Left => s.focus = at - 1,
            Key::Right if at + 1 < n && (at + 1) % cols != 0 => s.focus = at + 1,
            Key::Right => {}
            Key::Up if at >= cols => s.focus = at - cols,
            Key::Up if !s.chips.is_empty() => {
                self.focus_chips();
                return KeyOut::None;
            }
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
        // The cards of a channel page have no channel name: it is the one of the page.
        if let Some(c) = self.channel().filter(|_| matches!(cur, Sec::Channel(_))) {
            (card.channel, card.channel_id) = (c.name().to_string(), Some(c.id.clone()));
        }
        self.opened = Some(card.video_id.clone());
        self.from = self.thumbs.iter().find(|(k, _)| *k == i).map(|(_, r)| *r);
        // A video of a playlist page plays on in the list (REQ-YT-092).
        let list = if let Sec::Playlist(l) = cur { Some(l) } else { None };
        // It plays at once in the play overlay; this page stays (REQ-YT-150).
        let mut w = Watch::open_in(self.source.clone(), self.wake.clone(), self.threads, card, list, None, self.positions.clone());
        w.play_now();
        self.halt();
        self.kept = Some(w);
        self.pump_watch();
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
            Load::Ready if s.len() == 0 && self.cur == Sec::Search => Some((NO_RESULT, "")),
            Load::Ready if s.len() == 0 && s.nudge && self.cur == Sec::Home => Some((NUDGE, "")),
            Load::Ready if s.len() == 0 && self.cur == Sec::Playlists => Some((EMPTY_LISTS, EMPTY_HINT)),
            Load::Ready if s.len() == 0 && matches!(self.cur, Sec::Channel(_)) => Some((self.channel().map_or("", Channel::empty_text), "")),
            Load::Ready if s.len() == 0 => Some((if s.history_off { HISTORY_OFF } else { EMPTY_FEED }, EMPTY_HINT)),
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
        let nav = Rect::from_min_size(area.min, Vec2::new(st::NAV_W, area.height()));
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
    use crate::browse_scroll::{self as bs, Flick, Gesture, Origin, ScrollAnim, Scroller, Src, Under};
    use crate::theme::{flick, scroll::{PAGE, STEP}};
    use eframe::egui::{self, Event, MouseWheelUnit, PointerButton, Pos2, Rect, TouchPhase};
    use std::time::Instant;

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

    /// The chip bar: it scrolls sideways and rests at its stops, as a row of cards rests at a card
    /// (`docs/design/Y-HOME-CHIPS.md` section 4).
    #[derive(Debug, Default)]
    struct Strip {
        anim: ScrollAnim,
        /// The position of this frame.
        pos: f32,
        max: f32,
        /// Where it was drawn last. None: no bar.
        rect: Option<Rect>,
        /// The positions with a chip at the left end, rising, and `max`.
        stops: Vec<f32>,
        /// The part of a sideways wheel notch that did not move yet (REQ-UX-053).
        wheel: f32,
    }

    impl Strip {
        /// The name in the `[ui]` lines.
        const NAME: &'static str = "row=0";

        /// The stop nearest to `x`.
        fn near(&self, x: f32) -> f32 {
            self.stops.iter().copied().min_by(|a, b| (a - x).abs().total_cmp(&(b - x).abs())).unwrap_or(0.0)
        }

        /// The stop `n` chips on (negative: back) from the target.
        fn step(&self, n: i32) -> f32 {
            let mut at = self.anim.target();
            for _ in 0..n.unsigned_abs() {
                let next = if n > 0 { self.stops.iter().find(|s| **s > at + 0.5) } else { self.stops.iter().rev().find(|s| **s < at - 0.5) };
                at = next.copied().unwrap_or(at);
            }
            at
        }

        /// Held at `x`, on the way to the nearest stop.
        fn hold(&mut self, x: f32) {
            let x = x.clamp(0.0, self.max);
            self.anim.hold(x, self.near(x));
        }

        /// A fling stops where it is, then the bar goes to the nearest stop.
        fn stop(&mut self, now: Instant) -> Option<Origin> {
            let o = self.anim.origin()?;
            self.hold(self.anim.pos(now));
            self.anim.snap(STEP, now);
            Some(o)
        }
    }

    /// The `N` panes of a page and its gesture. The one under the pointer scrolls; the first one
    /// when there is none.
    #[derive(Debug)]
    pub struct Scroll<const N: usize> {
        panes: [Pane; N],
        strip: Strip,
        flick: Flick,
        /// The pane of the gesture.
        on: usize,
        /// The start of the program when the `[ui]` lines are on.
        t0: Option<Instant>,
        logs: Vec<String>,
    }

    impl<const N: usize> Scroll<N> {
        pub fn new(names: [&'static str; N]) -> Self {
            Scroll { panes: names.map(|name| Pane { name, anim: ScrollAnim::at(0.0), pos: 0.0, max: 0.0, rect: None }), strip: Strip::default(), flick: Flick::default(), on: 0, t0: None, logs: Vec::new() }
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

        /// Everything stops where it is.
        pub fn halt(&mut self) {
            for p in &mut self.panes {
                p.anim.jump(p.pos);
            }
            self.strip.anim.jump(self.strip.near(self.strip.pos));
            self.flick = Flick::default();
        }

        /// The chip bar of `old`, where it is; what moves it goes on.
        pub fn take_strip(&mut self, old: Self) {
            self.strip = old.strip;
        }

        /// The position and the target of the chip bar in this frame.
        pub fn strip(&self) -> (f32, f32) {
            (self.strip.pos, self.strip.anim.target())
        }

        /// The chip bar is drawn in `rect`: `content` points of chips, with `stops` (rising, from
        /// 0) for the left end.
        pub fn place_strip(&mut self, rect: Rect, content: f32, stops: impl Iterator<Item = f32>, now: Instant) {
            let s = &mut self.strip;
            s.rect = Some(rect);
            s.max = (content - rect.width()).max(0.0);
            s.stops = stops.filter(|x| *x < s.max).chain([s.max]).collect();
            s.pos = s.anim.pos(now);
            if s.pos > s.max || s.anim.target() > s.max {
                s.anim.jump(s.max);
                s.pos = s.max;
            }
        }

        /// A key moved the focus to a chip from `left` to `right`: into view between the end
        /// buttons, `edge` wide.
        pub fn reveal_strip(&mut self, left: f32, right: f32, edge: f32, now: Instant) {
            let s = &mut self.strip;
            let (at, view) = (s.anim.target(), s.rect.map_or(0.0, |r| r.width()));
            let to = if left - edge < at { left - edge } else { at.max(right + edge - view) };
            s.anim.scroll_to(to.clamp(0.0, s.max), STEP, now);
        }

        /// An end button: one page of the bar less the 2 buttons (`edge` wide), to a stop.
        pub fn page_strip(&mut self, right: bool, edge: f32, now: Instant) {
            let s = &mut self.strip;
            let (at, page) = (s.anim.target(), s.rect.map_or(0.0, |r| r.width()) - 2.0 * edge);
            let to = if right {
                s.stops.iter().rev().copied().find(|x| *x > at + 0.5 && *x <= at + page)
            } else {
                s.stops.iter().copied().find(|x| *x < at - 0.5 && *x >= at - page)
            };
            let to = to.unwrap_or_else(|| s.step(if right { 1 } else { -1 }));
            s.anim.scroll_to(to, PAGE, now);
        }

        /// `end_frame` of the chip bar, which is drawn also while the page has no card.
        pub fn end_strip(&mut self, ctx: &egui::Context, now: Instant) {
            if self.t0.is_some()
                && let Some(f) = self.strip.anim.frame(now)
            {
                eprintln!("{}", bs::log_line(Strip::NAME, f, 1.0));
            }
            if self.strip.anim.settle(now) {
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
            self.strip.rect = None;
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
            let (at, view) = (self.target(i), self.panes[i].rect.map_or(0.0, |r| r.height()));
            if top < at {
                self.key_to(i, top, now);
            } else if bottom > at + view {
                self.key_to(i, bottom - view + crate::theme::youtube::BOTTOM_PAD / 2.0, now);
            }
        }

        /// A key scrolls pane `i` to `to`.
        pub fn key_to(&mut self, i: usize, to: f32, now: Instant) {
            let p = &mut self.panes[i];
            p.anim.scroll_to(p.keep(to), STEP, now);
        }

        /// Page key `k` on pane `i`, which `End` scrolls to `end`: the target before and after it.
        pub fn page_key(&mut self, i: usize, k: PageKey, end: f32, now: Instant) -> (f32, f32) {
            let p = &mut self.panes[i];
            let (old, view) = (p.anim.target(), p.rect.map_or(0.0, |r| r.height()));
            let from = p.anim.page_from(k.target(0.0, view, 0.0), now);
            let to = p.keep(k.target(from, view, end.max(old)));
            p.anim.page_to(to, now);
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
            for p in &mut self.panes {
                if self.t0.is_some()
                    && let Some(f) = p.anim.frame(now)
                {
                    eprintln!("{}", bs::log_line(p.name, f, 1.0));
                }
                if p.anim.settle(now) {
                    ctx.request_repaint();
                }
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
            if on && (self.panes[0].rect.is_some() || self.strip.rect.is_some()) {
                self.events(ctx, now);
            } else {
                self.drop_gesture(now);
                self.flick = Flick::default();
            }
            self.strip.pos = self.strip.anim.pos(now);
            for p in &mut self.panes {
                p.pos = p.anim.pos(now);
            }
            std::mem::take(&mut self.logs)
        }

        /// What is under `at`, for a gesture.
        fn under(&self, at: Option<Pos2>) -> Under {
            let row = at.is_some_and(|q| self.strip.rect.is_some_and(|r| r.contains(q))).then_some(0);
            Under { page: self.panes[0].rect.is_some(), row, ep: false }
        }

        /// The gesture ends without a release: a held chip bar goes to its stop.
        fn drop_gesture(&mut self, now: Instant) {
            if let Some(Some(Scroller::Row(_))) = self.flick.g.take().and_then(|g| g.on) {
                self.strip.anim.snap(STEP, now);
            }
        }

        fn events(&mut self, ctx: &egui::Context, now: Instant) {
            let line_px = ctx.options(|o| o.input_options.line_scroll_speed);
            let (events, hover, down) = ctx.input(|i| (i.events.clone(), i.pointer.latest_pos(), i.pointer.primary_down()));
            // The release went to a screen over the page: that drag is over.
            let released = |e: &Event| matches!(e, Event::PointerButton { button: PointerButton::Primary, pressed: false, .. });
            if !down && self.flick.g.as_ref().is_some_and(|g| !g.pad) && !events.iter().any(released) {
                self.drop_gesture(now);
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
                        self.drop_gesture(now);
                        let (pane, under) = (self.panes.iter().position(|p| p.rect.is_some_and(|r| r.contains(pos))), self.under(Some(pos)));
                        if pane.is_some() || under.row.is_some() {
                            self.on = pane.unwrap_or(0);
                            self.flick.g = Some(Gesture::press(pos.to_vec2(), under, now));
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
                        self.drop_gesture(now);
                        self.on = self.pane_at(hover);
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
                        } else {
                            // Up and down: a fling of the bar stops, one of the page goes on.
                            self.strip.stop(now);
                        }
                        if modifiers.shift {
                            dx += (delta.x + delta.y) * f;
                        } else {
                            (dy, dx, py) = (dy + delta.y * f, dx + delta.x * f, py + delta.y * px);
                        }
                    }
                    // The page keys add to the movement of the page (REQ-PLAY-079).
                    ref e if PageKey::pressed(e) => drop(self.strip.stop(now)),
                    Event::Key { pressed: true, .. } => {
                        self.stop_flings(now);
                    }
                    _ => {}
                }
            }
            if py != 0.0 && dy.abs() >= dx.abs() {
                self.wheel(self.pane_at(hover), -py, now);
            } else if dx != 0.0 && self.under(hover).row.is_some() {
                self.strip_wheel(-dx, now);
            }
        }

        /// `d` notches of the sideways wheel on the chip bar, forward positive: 1 chip for each
        /// whole notch; a turn drops the rest (REQ-UX-053).
        fn strip_wheel(&mut self, d: f32, now: Instant) {
            let s = &mut self.strip;
            if s.wheel * d < 0.0 {
                s.wheel = 0.0;
            }
            s.wheel += d;
            let n = s.wheel.trunc();
            s.wheel -= n;
            let to = s.step(n as i32);
            s.anim.scroll_to(to, STEP, now);
        }

        /// `d` points of the wheel, forward positive (`App::wheel_inertia`).
        fn wheel(&mut self, i: usize, d: f32, now: Instant) {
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
            let row = matches!(g.on, Some(Some(Scroller::Row(_))));
            if decided.is_some() {
                g.start = if row { self.strip.anim.pos(now) } else { p.anim.pos(now) };
            }
            let to = g.start + g.offset();
            if row {
                self.strip.hold(to);
            } else if let Some(Some(_)) = g.on {
                p.anim.jump(p.keep(to));
            }
            if let Some(d) = decided {
                let what = match d {
                    Some(Scroller::Row(_)) => Strip::NAME,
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
            let Some(Some(s)) = g.on else { return };
            let v = g.speed(end, flick::SPEED_WINDOW).clamp(-flick::MAX_SPEED, flick::MAX_SPEED);
            self.ui(|t| format!("fling v={:.0} src={} t={:.3} last={:.3}", v.abs(), src.name(), t(now), t(g.last)));
            if let Scroller::Row(_) = s {
                self.release_strip(v, src, now);
                return;
            }
            let p = &mut self.panes[self.on];
            let at = p.anim.pos(now);
            self.logs.push(format!("youtube drag end {} pos={at:.1} v={v:.0} src={}", p.name, src.name()));
            if v.abs() < flick::MIN_SPEED {
                return;
            }
            let to = p.keep(bs::fling_end(at, v, flick::FLING));
            p.anim.fling(to, bs::fling_time(at, to, v, flick::FLING), now);
        }

        /// The bar was let go at the speed `v`: one move to the stop nearest to the natural end
        /// of the fling, as a row of cards (`App::release`).
        fn release_strip(&mut self, v: f32, src: Src, now: Instant) {
            let s = &mut self.strip;
            let at = s.anim.pos(now);
            self.logs.push(format!("youtube drag end {} pos={at:.1} v={v:.0} src={}", Strip::NAME, src.name()));
            let to = s.near(bs::fling_end(at, v, flick::FLING).clamp(0.0, s.max));
            let time = bs::fling_time(at, to, v, flick::FLING + STEP);
            if v.abs() < flick::MIN_SPEED || time.is_zero() {
                s.anim.snap(STEP, now);
            } else {
                s.anim.fling(to, time, now);
            }
        }

        /// Stop every fling and wheel movement where it is (`App::stop_flings`): what started it.
        fn stop_flings(&mut self, now: Instant) -> Option<Origin> {
            let mut any = self.strip.stop(now);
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
    pub fn count(search: bool, main_w: f32, body_h: f32) -> usize {
        if search {
            return (body_h / search_row_h()).ceil().max(1.0) as usize;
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
        let search = self.cur == Sec::Search;
        let n = skel::count(search, main.width(), body.height());
        let c = Self::skeleton_color(ctx);
        let bp = p.with_clip_rect(body.intersect(p.clip_rect()));
        let mt = metrics(main.width());
        for i in 0..n {
            if search {
                skel::row(&bp, main.left() + st::PAD, body.top() + i as f32 * search_row_h(), main.width(), c);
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
        if cur == Sec::Search {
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
            let bar = Rect::from_min_size(body.min, Vec2::new(body.width(), st::CHIP_BAR_H));
            self.draw_chips(ui, bar, now);
            body.min.y += st::CHIP_BAR_H;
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
            let big = if text == LOADING || text == SEARCH_HINT || text == NO_RESULT || text == EMPTY_FEED || text == EMPTY_LISTS || text == HISTORY_OFF || text == NUDGE || text == channel::NO_VIDEOS { st::TEXT_DIM } else { Color32::WHITE };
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
        let mt = metrics(main.width());
        let (cols, row_h) = if search { (1, search_row_h()) } else { (mt.cols, mt.row_h) };
        let bar = self.bar_focus;
        let editing = self.editing;
        let ring = self.zone == Zone::Grid && self.keyed && !editing && !bar;
        let view_h = body.height();
        let Some(s) = self.secs.get_mut(&cur) else { return };
        let lists = !s.lists.is_empty();
        let n = s.len();
        s.focus = s.focus.min(n.saturating_sub(1));
        let rows = n.div_ceil(cols);
        // The next page is on its way: one more row, of skeletons (REQ-YT-102).
        // An empty next page that is followed by another one keeps that row, so the page does not
        // jump up between the two (REQ-YT-112 (b)).
        let end_h = if s.ended() { END_H } else { 0.0 };
        // The end of the page is near: the next page (REQ-YT-062).
        let ask = s.load == Load::Ready && s.next.is_some() && !s.more && !s.more_failed && s.scroll.pos(0) + view_h + st::MORE_ROWS * row_h >= rows as f32 * row_h + st::BOTTOM_PAD;
        let more_row = s.more || ask;
        let content_h = (rows + usize::from(more_row)) as f32 * row_h + end_h + st::BOTTOM_PAD;
        s.scroll.place(0, body, content_h, now);
        for k in page_keys {
            // `End`: the last loaded row, not the row of skeletons under it.
            let end = content_h - if more_row { row_h } else { 0.0 } - view_h;
            let (old, at) = s.scroll.page_key(0, k, end, now);
            let items: Vec<(f32, f32)> = (0..rows).map(|r| (r as f32 * row_h, row_h - st::ROW_GAP)).collect();
            if let Some(r) = k.focus(&items, (s.focus / cols) as f32 * row_h - old, at, view_h) {
                s.focus = (r * cols + s.focus % cols).min(n - 1);
            }
        }
        if s.reveal {
            s.reveal = false;
            let top = (s.focus / cols) as f32 * row_h;
            // The last row comes into view with the line under it.
            let bottom = top + row_h - st::ROW_GAP + if s.focus / cols + 1 == rows { end_h } else { 0.0 };
            s.scroll.reveal(0, top, bottom, now);
        }
        // The animated position: the cards, and the end of the page below (REQ-YT-112 (a)).
        let (scroll, target, focus) = (s.scroll.pos(0), s.scroll.target(0), s.focus);
        let no_click = s.scroll.no_click();
        s.scroll.end_frame(ctx, now);
        let first = (scroll / row_h).floor() as usize;
        let last = (((scroll + view_h) / row_h).ceil() as usize).min(rows);
        let mut clicked = None;
        let mut to_channel = None;
        self.thumbs.clear();
        for row in first..last {
            for col in 0..cols {
                let i = row * cols + col;
                if i >= n {
                    break;
                }
                let (x, y) = if search { (main.left() + st::PAD, body.top() - scroll + row as f32 * row_h) } else { (main.left() + st::PAD + col as f32 * (mt.card_w + st::GAP), body.top() - scroll + row as f32 * row_h) };
                let hit;
                let thumb;
                // The channel name of the card: its place and the widest width.
                let mut name = None;
                if search {
                    let c = &s.cards[i];
                    thumb = Rect::from_min_size(Pos2::new(x, y), Vec2::new(st::SEARCH_THUMB_W, (st::SEARCH_THUMB_W * 9.0 / 16.0).round()));
                    hit = Rect::from_min_size(Pos2::new(x, y), Vec2::new((main.width() - 2.0 * st::PAD).max(0.0), thumb.height()));
                    picture(&bp, thumb, tex(ctx, &c.video_id, &c.thumbnail));
                    if c.length_secs > 0 {
                        badge(&bp, thumb, &length_text(c.length_secs));
                    }
                    progress_bar(&bp, thumb, self.positions.progress(&c.video_id, c.served()));
                    let (tx, tw) = (thumb.right() + st::SEARCH_GAP, (hit.right() - thumb.right() - st::SEARCH_GAP).max(40.0));
                    let mut ty = y + 2.0;
                    ty += paint_text(ui, &bp, Pos2::new(tx, ty), &c.title, st::FONT_TITLE + 2.0, Color32::WHITE, tw, 2) + 4.0;
                    let meta = [Some(c.channel.clone()).filter(|c| !c.is_empty()), stats_text(c)].into_iter().flatten().collect::<Vec<_>>().join(" · ");
                    if !meta.is_empty() {
                        name = Some((Pos2::new(tx, ty), tw));
                        ty += paint_text(ui, &bp, Pos2::new(tx, ty), &meta, st::FONT_META, st::TEXT_DIM, tw, 1) + 6.0;
                    }
                    if let Some(sum) = &c.summary {
                        paint_text(ui, &bp, Pos2::new(tx, ty), sum, st::FONT_META, st::TEXT_DIM, tw, 2);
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
                } else {
                    let c = &s.cards[i];
                    thumb = Rect::from_min_size(Pos2::new(x, y), Vec2::new(mt.card_w, mt.thumb_h));
                    hit = Rect::from_min_size(Pos2::new(x, y), Vec2::new(mt.card_w, mt.thumb_h + st::TEXT_H - 8.0));
                    picture(&bp, thumb, tex(ctx, &c.video_id, &c.thumbnail));
                    if c.length_secs > 0 {
                        badge(&bp, thumb, &length_text(c.length_secs));
                    }
                    progress_bar(&bp, thumb, self.positions.progress(&c.video_id, c.served()));
                    let mut ty = y + mt.thumb_h + st::TEXT_TOP;
                    let h = paint_text(ui, &bp, Pos2::new(x, ty), &c.title, st::FONT_TITLE, Color32::WHITE, mt.card_w, 2);
                    ty += h.max(st::TITLE_LINE_H) + 3.0;
                    if !c.channel.is_empty() {
                        name = Some((Pos2::new(x, ty), mt.card_w));
                        paint_text(ui, &bp, Pos2::new(x, ty), &c.channel, st::FONT_META, st::TEXT_DIM, mt.card_w, 1);
                        ty += st::META_LINE_H;
                    }
                    if let Some(t) = stats_text(c) {
                        paint_text(ui, &bp, Pos2::new(x, ty), &t, st::FONT_META, st::TEXT_DIM, mt.card_w, 1);
                    }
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
                    && name_link(ui, &bp, body, at, c, FontId::proportional(st::FONT_META), w, egui::Id::unique(("yt-card-channel", cur.name(), i)))
                    && !no_click
                {
                    to_channel = Some((i, id.clone(), c.clone()));
                }
                if ring && i == focus {
                    browse_home::focus_ring(&bp, thumb, st::RADIUS);
                }
            }
        }
        if more_row {
            let c = Self::skeleton_color(ctx);
            let y = body.top() - scroll + rows as f32 * row_h;
            for col in 0..cols {
                if search {
                    skel::row(&bp, main.left() + st::PAD, y, main.width(), c);
                } else {
                    skel::card(&bp, main.left() + st::PAD + col as f32 * (mt.card_w + st::GAP), y, &mt, c);
                }
            }
        }
        if end_h > 0.0 {
            let y = body.top() - scroll + rows as f32 * row_h + end_h / 2.0;
            bp.text(Pos2::new(body.center().x, y), Align2::CENTER_CENTER, END_OF_LIST, FontId::proportional(st::FONT_HINT), st::TEXT_DIM);
        }
        self.layout_line = Some(format!("[ui] layout youtube page={} items={} cols={} card={:.0}x{:.0} focus={} scroll={:.0}{}{}", cur.name(), n, cols, if search { st::SEARCH_THUMB_W } else { mt.card_w }, if search { search_row_h() } else { mt.thumb_h }, focus, target, if more_row { " skeleton_row=1" } else { "" }, if end_h > 0.0 { " end=1" } else { "" }));
        if ask {
            self.request(cur.clone(), true);
        }
        if let Some((i, id, name)) = to_channel {
            self.keyed = false;
            self.zone = Zone::Grid;
            if let Some(s) = self.secs.get_mut(&cur) {
                s.focus = i;
            }
            self.open_channel(id, name, "card");
        } else if let Some(i) = clicked {
            self.keyed = false;
            self.editing = false;
            self.zone = Zone::Grid;
            if let Some(s) = self.secs.get_mut(&cur) {
                s.focus = i;
            }
            self.activate(i);
        }
    }

    /// The chip bar of the shown page in `bar`, with its end buttons (REQ-YT-131,
    /// `docs/design/Y-HOME-CHIPS.md`), and its clicks.
    fn draw_chips(&mut self, ui: &mut egui::Ui, bar: Rect, now: Instant) {
        let ring = self.zone == Zone::Chips && self.cur_focus_visible();
        let Some(s) = self.secs.get_mut(&self.cur) else { return };
        let p = ui.painter_at(bar);
        // The chips from the left end of the content.
        let mut x = st::PAD;
        let mut chips = Vec::with_capacity(s.chips.len());
        for (i, c) in s.chips.iter().enumerate() {
            let color = if i == s.chip { st::CHIP_SELECTED_TEXT } else { Color32::WHITE };
            let text = p.layout_no_wrap(c.text.clone(), FontId::proportional(st::FONT_CHIP), color);
            let w = text.size().x + 2.0 * st::CHIP_PAD_X;
            chips.push((x, w, text, color));
            x += w + st::CHIP_GAP;
        }
        let content = x - st::CHIP_GAP + st::PAD;
        let edge = st::CHIP_ARROW_W;
        s.scroll.place_strip(bar, content, chips.iter().map(|(x, ..)| (x - edge).max(0.0)), now);
        if std::mem::take(&mut s.chip_reveal)
            && let Some((x, w, ..)) = chips.get(s.chip_focus)
        {
            s.scroll.reveal_strip(*x, x + w, edge, now);
        }
        let ((pos, _), no_click) = (s.scroll.strip(), s.scroll.no_click());
        let max = (content - bar.width()).max(0.0);
        let (left, right) = (pos > 0.5, pos < max - 0.5);
        // The part of the bar that the buttons do not cover.
        let open = Rect::from_min_max(Pos2::new(bar.left() + if left { edge } else { 0.0 }, bar.top()), Pos2::new(bar.right() - if right { edge } else { 0.0 }, bar.bottom()));
        let mut picked = None;
        for (i, (x, w, text, color)) in chips.into_iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(bar.left() + x - pos, bar.top() + st::CHIP_TOP), Vec2::new(w, st::CHIP_H));
            let vis = r.intersect(open);
            if !vis.is_positive() {
                continue;
            }
            let resp = ui.interact(vis, egui::Id::unique(("yt-chip", i)), Sense::click());
            let bg = if i == s.chip {
                st::CHIP_SELECTED
            } else if resp.hovered() {
                st::CHIP_HOVER
            } else {
                st::CHIP_BG
            };
            p.rect_filled(r, st::CHIP_RADIUS, bg);
            p.galley(r.center() - text.size() / 2.0, text, color);
            if ring && i == s.chip_focus {
                browse_home::focus_ring(&p, r, st::CHIP_RADIUS);
            }
            if resp.clicked() && !no_click {
                picked = Some(i);
            }
        }
        for (on, forward) in [(left, false), (right, true)] {
            if !on {
                continue;
            }
            let at = if forward { bar.right() - edge } else { bar.left() };
            let r = Rect::from_min_size(Pos2::new(at, bar.top()), Vec2::new(edge, bar.height()));
            let resp = ui.interact(r, egui::Id::unique(("yt-chip-page", forward)), Sense::click());
            p.rect_filled(r, 0.0, crate::theme::browse::BG);
            let (c, d) = (Pos2::new(r.center().x, bar.top() + st::CHIP_TOP + st::CHIP_H / 2.0), if forward { 4.0 } else { -4.0 });
            let stroke = Stroke::new(2.5, if resp.hovered() { Color32::WHITE } else { st::NAV_TEXT });
            p.line_segment([Pos2::new(c.x - d, c.y - 8.0), Pos2::new(c.x + d, c.y)], stroke);
            p.line_segment([Pos2::new(c.x + d, c.y), Pos2::new(c.x - d, c.y + 8.0)], stroke);
            if resp.clicked() && !no_click {
                s.scroll.page_strip(forward, edge, now);
            }
        }
        s.scroll.end_strip(ui.ctx(), now);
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
        // A pick opens the playlist: one `browse` request, the cards of the file.
        y.activate(0);
        y.poll();
        assert_eq!(y.cur, Sec::Playlist("PLfake1".into()));
        assert_eq!((y.heading(), y.cards_of(&y.cur.clone()).len(), y.nav_index()), ("週末單車路線".to_string(), 8, Some(2)));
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
        let (mut y, spy) = yt(None);
        y.show(Sec::Playlist("PLfake4".into()));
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
                let body_h = h - 80.0 - st::HEAD_H;
                assert_eq!(n, skel::count(name == "search", w - st::NAV_W, body_h), "{name} {w}x{h}");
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
            assert_eq!(skeleton_of(&draw_once(&mut y, &ctx, 1280.0, 720.0)), Some(skel::count(false, 1280.0 - st::NAV_W, 720.0 - 80.0 - st::HEAD_H)));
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
            Page { cards: vec![card; cards], next: next.map(|t| Continuation { kind: YcKind::Browse, token: t.into() }), history_off: false, logged_out: false, nudge: false, chips: Vec::new() }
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
        let m = metrics(1280.0 - st::NAV_W);
        assert!(line.contains(&format!("card={:.0}x{:.0}", m.card_w, m.thumb_h)), "{line}");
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

    /// A source whose first home is the nudge text and whose later homes have cards.
    struct Nudge {
        inner: FakeYt,
        homes: std::sync::atomic::AtomicUsize,
    }
    impl YtSource for Nudge {
        fn home(&self) -> Res<Page> {
            if self.homes.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
                Ok(Page { cards: Vec::new(), next: None, history_off: false, logged_out: true, nudge: true, chips: Vec::new() })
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
            false
        }
    }

    /// Y-ANON Redo 3: the home is the nudge text; a play ends: the home is asked once more and
    /// has cards. A home with cards is not asked again at the next end of a play.
    #[test]
    fn nudge_home_is_reloaded_once_after_a_play() {
        let src = Arc::new(Nudge { inner: FakeYt::load(&fixtures()).unwrap(), homes: 0.into() });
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
        // The grid of the home page: 2 columns at the default size (780 wide main area).
        y.pick_nav(0);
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
        assert_eq!(y.cols(), 3);
        // 12 cards, 3 per line: the last line is full. Remove 1: a line of 2.
        y.secs.get_mut(&Sec::Home).unwrap().cards.pop();
        y.secs.get_mut(&Sec::Home).unwrap().focus = 7;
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
    }

    impl Win {
        fn new(y: Yt) -> Win {
            let mut w = Win { y, ctx: egui::Context::default(), now: Instant::now() };
            // The watch page is measured by the first frame and in range from the second on.
            w.frame(0, vec![]);
            w.frame(0, vec![]);
            w
        }

        /// One frame `ms` later, as the window does it: the scroll input, the key, the drawing.
        fn frame(&mut self, ms: u64, events: Vec<Event>) {
            self.now += Duration::from_millis(ms);
            let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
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

    fn rising(v: &[f32]) -> bool {
        v.windows(2).all(|w| w[1] >= w[0])
    }

    /// Every scrolling page with its pane and a place over it: the home, the search results, a
    /// playlist, the 2 columns of the watch page.
    fn pages() -> Vec<(&'static str, Win, usize, f32)> {
        let home = yt(None).0;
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
            let v = w.run(i, 640);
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
            w.run(i, 200);
            assert_eq!(w.at(i), (300.0, 300.0), "{name}: too slow to go on");
            assert_eq!(open(&w), page, "{name}: a drag opens nothing");
            // 200 points in 50 ms: it goes on, then a press stops it and opens nothing.
            w.drag(x, 600.0, -20.0, 10);
            w.frame(1, vec![button(x, 400.0, false)]);
            let v = w.run(i, 200);
            assert!(rising(&v) && *v.last().unwrap() > 550.0, "{name}: {v:?}");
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
            w.frame(16, vec![moved(400.0, 300.0)]);
            w
        };
        for (d, opens) in [(4.0, true), (10.0, false)] {
            let mut w = start();
            w.frame(16, vec![button(400.0, 300.0, true)]);
            w.frame(16, vec![moved(400.0, 300.0 - d)]);
            w.frame(16, vec![button(400.0, 300.0 - d, false)]);
            assert_eq!(w.y.take_play().is_some(), opens, "{d}");
        }
        let mut w = start();
        w.frame(16, vec![notch(-1.0)]);
        w.frame(80, vec![]);
        w.frame(16, vec![button(400.0, 300.0, true)]);
        assert_eq!(w.at(0).0, w.at(0).1);
        w.frame(16, vec![button(400.0, 300.0, false)]);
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
            let view = 720.0 - 80.0 - if i == 1 || name == "watch" { st::WATCH_BACK_H } else { st::HEAD_H } - if name == "home" { st::CHIP_BAR_H } else { 0.0 };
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
                "home" | "playlist" => {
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

    /// The rows of the grid of `w`: columns, row height, view height.
    fn grid_of(name: &str) -> (usize, f32, f32) {
        let view = 720.0 - 80.0 - st::HEAD_H - if name == "home" { st::CHIP_BAR_H } else { 0.0 };
        if name == "search" { (1, search_row_h(), view) } else { (metrics(1280.0 - st::NAV_W).cols, metrics(1280.0 - st::NAV_W).row_h, view) }
    }

    /// REQ-PLAY-079 on the grid pages: `Page Down` is one view, the focus stays in its column and
    /// is fully in view; `Page Up` goes back; `Home` and `End` go to the first and the last loaded
    /// row; at the ends nothing moves.
    #[test]
    fn page_keys_on_the_grid_pages() {
        for (name, mut w, i, _) in pages().into_iter().take(3) {
            let (cols, row_h, view) = grid_of(name);
            let cur = w.y.cur.clone();
            let col = 1.min(cols - 1);
            w.y.secs.get_mut(&cur).unwrap().focus = col;
            w.frame(16, vec![key(egui::Key::PageDown)]);
            let max = w.y.secs[&cur].len().div_ceil(cols) as f32 * row_h;
            assert_eq!(w.at(i).1, view.min(max + st::BOTTOM_PAD - view), "{name}");
            let v = w.run(i, 800);
            assert!(rising(&v) && w.at(i).0 == w.at(i).1, "{name}: {v:?}");
            let f = w.y.focus_of(&cur);
            let top = (f / cols) as f32 * row_h;
            assert!(f % cols == col && top >= w.at(i).0 - 0.5 && top + row_h - st::ROW_GAP <= w.at(i).0 + view + 0.5, "{name}: {f}");
            w.frame(16, vec![key(egui::Key::PageUp)]);
            w.run(i, 800);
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
            assert!((f / cols) as f32 * row_h + row_h - st::ROW_GAP <= end + view, "{name}: the row is in view");
            assert_eq!(*w.run(i, 2500).last().unwrap(), end, "{name}");
            w.frame(16, vec![key(egui::Key::Home)]);
            assert_eq!((w.at(i).1, w.y.focus_of(&cur)), (0.0, col), "{name}");
        }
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
        for _ in 0..100 {
            w.frame(16, vec![]);
            w.y.poll();
        }
        assert_eq!((more(&spy), w.at(0), w.y.focus_of(&Sec::Home)), (1, (end, end), f));
        assert!(w.y.cards_of(&Sec::Home).len() > n);
        w.frame(16, vec![key(egui::Key::End)]);
        assert!(w.at(0).1 > end && w.y.focus_of(&Sec::Home) > f);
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
        assert_eq!(w.at(0), (at, at), "back at the same place, nothing goes on");
    }

    // ---- Y-HOME-CHIPS (REQ-YT-130 to 132) ----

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

    /// REQ-YT-131: the bar is one line between the heading and the cards; without chips the cards
    /// start under the heading.
    #[test]
    fn chip_bar_is_drawn_only_when_the_home_has_chips() {
        let first = "三十分鐘做完的夜市小吃";
        let at = |t: &[(String, Pos2)], s: &str| t.iter().find(|(x, _)| x == s).map(|(_, p)| *p);
        let (mut y, _) = yt(None);
        assert_eq!((y.chips().0.len(), y.chips().1), (20, 0));
        let (with, line) = texts(&mut y);
        let (all, food, card) = (at(&with, "全部").unwrap(), at(&with, "料理").unwrap(), at(&with, first).unwrap());
        assert!(all.y == food.y && all.x < food.x && all.y > st::HEAD_H && all.y < st::HEAD_H + st::CHIP_BAR_H && card.y > all.y, "{all} {food} {card}");
        assert!(line.ends_with(" chips=20 chip=0"), "{line}");
        let (mut y, _) = yt(Some("nochips"));
        let (without, line) = texts(&mut y);
        assert_eq!((y.load_of(&Sec::Home), at(&without, "全部")), (Some(Load::Ready), None));
        assert_eq!(at(&without, first).unwrap().y, card.y - st::CHIP_BAR_H, "no empty line");
        assert!(!line.contains("chip"), "{line}");
        // The other pages have no bar.
        let (mut y, _) = yt(None);
        y.pick_nav(1);
        y.poll();
        assert!(at(&texts(&mut y).0, "全部").is_none());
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
    /// same chip; the keyboard reaches the bar.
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
        assert_eq!(y.zone, Zone::Chips);
        y.key(Key::Down);
        assert_eq!(y.zone, Zone::Chips, "no card to go to");
        y.key(Key::Left);
        y.key(Key::Enter);
        y.poll();
        assert_eq!((y.chips().1, y.load_of(&Sec::Home)), (18, Some(Load::Ready)));
    }

    /// REQ-YT-132: up to the selected chip, sideways, `Enter`, down to the first card; the
    /// choice stays after the watch page and the subscriptions, with no request.
    #[test]
    fn chip_keys_and_the_choice_stays() {
        let (mut y, spy) = yt(None);
        y.zone = Zone::Grid;
        assert_eq!((y.key(Key::Up), y.zone), (KeyOut::None, Zone::Chips));
        y.key(Key::Right);
        y.key(Key::Right);
        assert_eq!(y.chips().1, 0, "the focus alone selects nothing");
        y.key(Key::Enter);
        y.poll();
        assert_eq!((y.chips().1, y.zone), (2, Zone::Chips));
        y.key(Key::Down);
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
        // Up on the bar goes to the top bar, left of the first chip to the list.
        y.zone = Zone::Grid;
        y.key(Key::Up);
        assert_eq!(y.key(Key::Up), KeyOut::Bar);
        for _ in 0..3 {
            y.key(Key::Left);
        }
        assert_eq!(y.zone, Zone::Nav(0));
        // A new window starts with the chip of the answer.
        assert_eq!(yt(None).0.chips().1, 0);
    }

    /// REQ-YT-131, REQ-UX-068 (2), REQ-UX-069 (3): the wheel moves one chip, a drag and a fling
    /// rest at a chip, the buttons move a page; the cards stay; a drag picks nothing.
    #[test]
    fn chip_bar_scrolls_sideways() {
        let strip = |w: &Win| w.y.secs[&Sec::Home].scroll.strip();
        let side = |dx: f32| Event::MouseWheel { unit: MouseWheelUnit::Line, delta: Vec2::new(dx, 0.0), phase: TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: Modifiers::NONE };
        let run = |w: &mut Win, ms: u64| {
            let mut v = vec![strip(w).0];
            for _ in 0..ms / 16 {
                w.frame(16, vec![]);
                v.push(strip(w).0);
            }
            v
        };
        let y0 = 80.0 + st::HEAD_H + st::CHIP_BAR_H / 2.0;
        let mut w = Win::new(yt(None).0);
        w.frame(16, vec![moved(700.0, y0), side(-1.0)]);
        let one = strip(&w).1;
        assert!(one > 0.0);
        let v = run(&mut w, 224);
        assert!(rising(&v) && v.iter().filter(|p| **p > 0.0 && **p < one).count() >= 8 && strip(&w).0 == one, "{v:?}");
        // Small amounts add up to a notch.
        for _ in 0..3 {
            w.frame(16, vec![side(-0.3)]);
        }
        assert_eq!(strip(&w).1, one);
        w.frame(16, vec![side(-0.3)]);
        assert!(strip(&w).1 > one);
        run(&mut w, 320);
        // Back to the start: no way past it.
        for _ in 0..4 {
            w.frame(16, vec![side(1.0)]);
        }
        run(&mut w, 400);
        assert_eq!(strip(&w), (0.0, 0.0));
        // A slow drag of 200 follows the hand, then rests at a stop.
        w.frame(16, vec![moved(700.0, y0), button(700.0, y0, true)]);
        for k in 1..=20 {
            w.frame(10, vec![moved(700.0 - 10.0 * k as f32, y0)]);
        }
        assert_eq!(strip(&w).0, 200.0);
        w.frame(200, vec![button(500.0, y0, false)]);
        run(&mut w, 320);
        let (at, to) = strip(&w);
        assert!(at == to && (at - 200.0).abs() < 80.0, "{at} {to}");
        // A fast one goes on, and a press only stops it.
        w.frame(16, vec![button(700.0, y0, true)]);
        for k in 1..=5 {
            w.frame(10, vec![moved(700.0 - 20.0 * k as f32, y0)]);
        }
        w.frame(1, vec![button(600.0, y0, false)]);
        // The stop is near (26 points), so the fling takes about 26 ms (REQ-UX-099): the press
        // comes 21 ms after the release, while it still moves.
        let v = run(&mut w, 16);
        assert!(rising(&v) && *v.last().unwrap() > at + 110.0 && strip(&w).0 < strip(&w).1, "{v:?}");
        w.frame(5, vec![button(600.0, y0, true)]);
        w.frame(16, vec![button(600.0, y0, false)]);
        run(&mut w, 320);
        assert_eq!(strip(&w).0, strip(&w).1);
        assert_eq!((w.at(0), w.y.chips().1), ((0.0, 0.0), 0), "the page stays, nothing is picked");
        // The left button: back by pages to the start. The right one: 400 ms.
        for _ in 0..4 {
            w.frame(16, vec![moved(240.0, y0), button(240.0, y0, true)]);
            w.frame(16, vec![button(240.0, y0, false)]);
            run(&mut w, 480);
        }
        assert_eq!(strip(&w), (0.0, 0.0));
        let chip = w.y.chips().1;
        w.frame(16, vec![moved(1260.0, y0), button(1260.0, y0, true)]);
        w.frame(16, vec![button(1260.0, y0, false)]);
        let v = run(&mut w, 304);
        assert!(rising(&v) && strip(&w).0 < strip(&w).1, "{v:?}");
        run(&mut w, 200);
        assert!(strip(&w).0 == strip(&w).1);
        assert_eq!(w.y.chips().1, chip, "a button is no chip");
        // Up and down over the bar scrolls the page.
        w.frame(16, vec![moved(700.0, y0), notch(-1.0)]);
        assert_eq!(w.at(0).1, 120.0);
    }

    /// The bar scrolls while its page waits or failed, stays where it is over a pick, and the
    /// keyboard brings each chip into view.
    #[test]
    fn chip_bar_position_over_a_pick_and_with_keys() {
        let strip = |w: &Win| w.y.secs[&Sec::Home].scroll.strip();
        let mut w = Win::new(yt(None).0);
        w.y.zone = Zone::Grid;
        w.y.key(Key::Up);
        for _ in 0..19 {
            w.y.key(Key::Right);
            w.frame(16, vec![]);
        }
        for _ in 0..20 {
            w.frame(16, vec![]);
        }
        let end = strip(&w);
        assert!(end.0 > 0.0 && end.0 == end.1);
        w.y.key(Key::Right);
        w.frame(16, vec![]);
        assert_eq!(strip(&w), end, "the last chip is at the end");
        w.y.key(Key::Enter);
        w.frame(16, vec![]);
        assert_eq!((w.y.load_of(&Sec::Home), strip(&w)), (Some(Load::Loading), end));
        w.y.poll();
        w.frame(16, vec![]);
        assert_eq!(strip(&w), end);
        let y0 = 80.0 + st::HEAD_H + st::CHIP_BAR_H / 2.0;
        w.frame(16, vec![moved(700.0, y0), Event::MouseWheel { unit: MouseWheelUnit::Line, delta: Vec2::new(1.0, 0.0), phase: TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: Modifiers::NONE }]);
        assert!(strip(&w).1 < end.1, "the failed page");
        // A click picks the chip under the pointer.
        for _ in 0..20 {
            w.frame(16, vec![]);
        }
        let at = strip(&w);
        w.frame(16, vec![button(700.0, y0, true)]);
        w.frame(16, vec![button(700.0, y0, false)]);
        assert!(w.y.chips().1 != 19 && w.y.zone == Zone::Chips);
        assert_eq!(strip(&w), at, "a click does not move the bar");
    }

    /// A channel with 2 tabs. Every playlists page but the one at `list_at` has no playlist, as one
    /// with podcasts only; `fail`: the next pages fail.
    struct Filtered {
        list_at: usize,
        fail: bool,
        asked: Mutex<Vec<String>>,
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
