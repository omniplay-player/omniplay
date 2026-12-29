//! YouTube catalog data layer (Y-CATALOG, REQ-YT-040..047, docs/youtube/plan.md section 4).
//!
//! No screen here: the data for the browse pages. Only three requests go to the service:
//! `POST /youtubei/v1/browse`, `/search` and `/next` (REQ-YT-047). No telemetry, no write
//! request.
//!
//! - The User-Agent and `clientVersion` come from the helper `omniplay-ytbg --client-info`
//!   (the web page's own values, Y-CLIENT-INFO). It runs once per process and the values stay
//!   in memory. No helper or a failed helper: no request is sent and the error is
//!   `Error::NotInstalled`. No `clientVersion` from the page: no request is sent and the error
//!   is `Error::ProtocolChanged("clientVersion")`. The code has no fixed User-Agent or
//!   `clientVersion` string and reads neither from the environment or the command line.
//! - The login cookie is read by `Config::production` and sent as a header. Its value is never
//!   written to a log line or an error.
//! - A bad answer is `Error::ProtocolChanged(<field>)`. The field name only, never a value.
//!   There is no fallback to another client identity (lead decision 68, L5).
//! - Watch page data (Y-CATALOG-NEXT, REQ-YT-071, 072): `watch` reads description, chapters,
//!   related cards and the comment token from one `next` request. `comments` loads one page of
//!   top level comments. `WatchInfo::meta` has the texts of the web layout (REQ-YT-066..069) from
//!   the same `next` request; what the answer does not have stays empty. Read only. Logs carry counts, never a comment text or an author.
//! - Channel page (Y-CHANNEL, REQ-YT-170..173): `channel` reads the header and the tabs,
//!   `channel_videos` and `channel_playlists` one tab, with the `params` of the answer. No login
//!   needed. Nothing here subscribes, saves or queues.
//! - YouTube has no profiles: `profiles` and `switch_profile` give `Unsupported`.
use serde_json::{json, Value};
use sha1::{Digest, Sha1};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::youtube_bg::{self, ClientInfo};
use crate::service::{Profile, ProfileError, Secret};

/// The shown text when the helper is missing or fails (REQ-YT-047).
pub const NOT_INSTALLED_MSG: &str = "YouTube 元件沒有安裝";
/// The service origin (the production base URL).
pub const ORIGIN: &str = "https://www.youtube.com";
/// The `browseId` of the home recommendations (research 7.2).
pub const BROWSE_HOME: &str = "FEwhat_to_watch";
/// The `browseId` of the subscriptions (research 7.2).
pub const BROWSE_SUBSCRIPTIONS: &str = "FEsubscriptions";
/// The `browseId` that lists the account's playlists. Not confirmed: qa records the prefix and
/// length with T1..T6 (REQ-YT-045).
pub const BROWSE_PLAYLISTS: &str = "FEplaylist_aggregation";
/// The prefix of the `browseId` of one playlist (lead; to be confirmed by qa, REQ-YT-045).
pub const PLAYLIST_PREFIX: &str = "VL";
/// The prefix of the id of the list of a channel's videos for members only (REQ-YT-190 (c)).
const MEMBERS_LIST_PREFIX: &str = "UUMO";
/// The prefix of the id of a channel.
const CHANNEL_PREFIX: &str = "UC";
/// The widest thumbnail that is taken when there is one (REQ-YT-041).
const THUMB_MAX_WIDTH: u64 = 720;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

/// One video card (REQ-YT-041).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub video_id: String,
    pub title: String,
    pub channel: String,
    /// The id (`UC...`) of the channel page. None: the answer has none (REQ-YT-170).
    pub channel_id: Option<String>,
    pub length_secs: u64,
    pub thumbnail: String,
    /// The view count text as the service shows it. Empty when the answer has none.
    pub views: String,
    /// The upload time text as the service shows it. Empty when the answer has none.
    pub published: String,
    /// The second the web page resumes at (`startTimeSeconds` of the card). None: no resume
    /// (REQ-YT-093).
    pub resume_secs: Option<u64>,
    /// The watched share of the progress bar, 0..=100 (`startPercent`, or
    /// `percentDurationWatched` of a `videoRenderer`). None: no bar (REQ-YT-161).
    pub progress_pct: Option<u8>,
    /// The picture of the channel (REQ-YT-183). None: the answer has none.
    pub avatar: Option<String>,
    /// For members of the channel only (REQ-YT-190). The page hides or dims the card.
    pub members_only: bool,
}

/// One chapter of a video (REQ-YT-071).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chapter {
    pub title: String,
    pub start_secs: u64,
    /// The picture of the chapter card. None: the answer has none.
    pub thumbnail: Option<String>,
}

/// A piece of a description or a comment (REQ-YT-068 (e)).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextPart {
    Text(String),
    /// A timestamp as written (`00:39`) and its second (39).
    Time { text: String, secs: u64 },
}

/// A #tag of the first line of the description box (REQ-YT-068 (c)).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    /// As the service shows it, with the `#`.
    pub text: String,
    /// The term to search for: the text with the `#`.
    pub query: String,
}

/// One entry of the sort menu of the comments (REQ-YT-069 (c)).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentSort {
    pub title: String,
    /// `Catalog::comments` with this token gives the first page in this order.
    pub token: String,
    /// The order of the first page of `WatchInfo::comments`.
    pub selected: bool,
}

/// What the web layout of the watch page shows besides `WatchInfo` (REQ-YT-066..069). Texts are
/// as the service shows them. An empty field: the answer does not have it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WatchMeta {
    /// `觀看次數：1,397次`.
    pub views: Option<String>,
    /// The full date (`2026年12月25日`).
    pub date: Option<String>,
    /// The relative date (`22 小時前`).
    pub relative_date: Option<String>,
    pub tags: Vec<Tag>,
    /// `WatchInfo::description` in pieces.
    pub description: Vec<TextPart>,
    /// The name of the channel (`videoOwnerRenderer.title`). None: the answer has none. A Shorts
    /// card has no name, so the page takes it from here.
    pub channel: Option<String>,
    pub channel_avatar: Option<String>,
    /// The id of the channel page (REQ-YT-170).
    pub channel_id: Option<String>,
    /// `105位訂閱者`.
    pub subscribers: Option<String>,
    /// The account has subscribed to the channel.
    pub subscribed: bool,
    /// The number only, for example `5288`.
    pub comment_count: Option<String>,
    /// Empty: no sort menu.
    pub comment_sorts: Vec<CommentSort>,
}

/// One video of the playlist panel of a watch answer (REQ-YT-092).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaylistItem {
    pub video_id: String,
    pub title: String,
    pub channel: String,
    /// The video is for members of the channel only (REQ-YT-190).
    pub members_only: bool,
}

/// Where a video is in its playlist: `contents.twoColumnWatchNextResults.playlist.playlist`
/// (REQ-YT-092). `items` is the part of the list that the answer has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaylistPos {
    /// From 0.
    pub current_index: usize,
    pub total: usize,
    pub infinite: bool,
    pub items: Vec<PlaylistItem>,
}

impl PlaylistPos {
    /// The first video after `current` that everyone can play (REQ-YT-193 (b)), and its index in
    /// the playlist: only when that is less than `total` and the list has it. A mix (`isInfinite`)
    /// has no end: it gives no next.
    pub fn next_after(&self, current: &str) -> Option<(usize, &PlaylistItem)> {
        let at = self.position(current)?;
        let (n, item) = self.items[at + 1..].iter().enumerate().find(|(_, i)| !i.members_only)?;
        let index = self.current_index + 1 + n;
        (index < self.total).then_some((index, item))
    }

    /// The same before `current`: not from the first one, and only when the list has it.
    pub fn prev_before(&self, current: &str) -> Option<(usize, &PlaylistItem)> {
        let at = self.position(current)?;
        let (n, item) = self.items[..at].iter().rev().enumerate().find(|(_, i)| !i.members_only)?;
        Some((self.current_index.checked_sub(1 + n)?, item))
    }

    /// Where `current` is in `items`. None in a mix.
    fn position(&self, current: &str) -> Option<usize> {
        if self.infinite { None } else { self.items.iter().position(|i| i.video_id == current) }
    }
}

/// The watch page data of one video (REQ-YT-071).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WatchInfo {
    /// None: the answer has no playlist panel.
    pub playlist: Option<PlaylistPos>,
    /// Plain text. A link keeps its text only.
    pub description: String,
    /// Empty when the video has no chapters.
    pub chapters: Vec<Chapter>,
    pub related: CardPage,
    /// The token of the comment section. None: no comment section. Nothing is loaded here.
    pub comments: Option<String>,
    pub meta: WatchMeta,
    /// The video is for members of the channel only (REQ-YT-190).
    pub members_only: bool,
}

/// One top level comment (REQ-YT-072). Texts are as the service shows them. `text_parts` gives the
/// timestamps of `text`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comment {
    pub author: String,
    pub text: String,
    pub published: String,
    /// Empty when nobody liked it.
    pub likes: String,
    pub avatar: Option<String>,
    /// The author is the channel of the video: the author label (REQ-YT-069 (d)).
    pub by_channel: bool,
    /// The text of the pinned mark (`已由「@…」設為置頂`). None: not pinned.
    pub pinned: Option<String>,
}

/// One page of comments and the token of the next page. The last page has no token.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentPage {
    pub comments: Vec<Comment>,
    pub next: Option<String>,
}

/// One playlist of the account (REQ-YT-045).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaylistInfo {
    pub id: String,
    pub title: String,
    /// None: the answer has no number of videos.
    pub count: Option<u64>,
    /// None: the answer has no picture.
    pub thumbnail: Option<String>,
}

/// One page of playlists and the token of the next one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaylistPage {
    pub lists: Vec<PlaylistInfo>,
    pub next: Option<Continuation>,
}

/// The tabs of a channel that the channel page shows (REQ-YT-172).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelTabKind {
    Videos,
    Playlists,
}

/// One tab of a channel, from `tabs[]` of the answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelTab {
    pub kind: ChannelTabKind,
    /// The text of the service.
    pub title: String,
    pub browse_id: String,
    pub params: String,
}

/// The top of a channel page and its tabs (REQ-YT-171, 172). Texts are as the service shows them;
/// what the answer does not have is empty.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChannelInfo {
    pub name: Option<String>,
    pub avatar: Option<String>,
    /// `@...`.
    pub handle: Option<String>,
    /// The subscribers and the number of videos, in the order of the answer.
    pub facts: Vec<String>,
    /// The account has subscribed to the channel.
    pub subscribed: bool,
    /// Videos and playlists only, in the order of the answer.
    pub tabs: Vec<ChannelTab>,
}

/// Which request a continuation belongs to. The next page uses the same one (REQ-YT-046).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Browse,
    /// `browse` of the home, its chips and their next pages: the only answers whose Shorts
    /// shelves are shown (REQ-YT-200).
    Home,
    /// `browse` of the videos of a channel: the cards have no channel name.
    Channel,
    /// `browse` of a playlist whose videos are all for members only (REQ-YT-190 (c)).
    Members,
    Search,
    Next,
}

impl Kind {
    fn path(self) -> &'static str {
        match self {
            Kind::Browse | Kind::Home | Kind::Channel | Kind::Members => "/youtubei/v1/browse",
            Kind::Search => "/youtubei/v1/search",
            Kind::Next => "/youtubei/v1/next",
        }
    }
}

/// The token of the next page and the request it goes with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Continuation {
    pub kind: Kind,
    pub token: String,
}

/// One filter chip above the cards of the home (REQ-YT-130).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chip {
    /// The text of the service, as it is.
    pub text: String,
    /// The token of `Catalog::chip`. None (the chip of the whole home): read the home again.
    pub token: Option<String>,
    pub selected: bool,
}

/// Cards in the order of the service and the token of the next page, when there is one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardPage {
    pub cards: Vec<Card>,
    pub next: Option<Continuation>,
    /// The service answered with no card and says the watch history is off.
    pub history_off: bool,
    /// The answer says `loggedOut` is true (REQ-YT-094). The cards are still the answer's.
    pub logged_out: bool,
    /// The home has no recommendation of its own (a nudge to search, or no card): the page shows
    /// the text 「這裡沒有推薦，可以先搜尋」. `cards` is then empty.
    pub nudge: bool,
    /// The chips of the home, in the order of the service. Empty: no chip bar.
    pub chips: Vec<Chip>,
    /// The Shorts shelves of the home (REQ-YT-200), in the order of the answer. Other pages: none.
    pub shorts: Vec<ShortsShelf>,
}

/// One Shorts shelf of the home (REQ-YT-200).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShortsShelf {
    /// The number of `CardPage::cards` that are before the shelf in `contents[]` (REQ-YT-201 (b)).
    pub before: usize,
    /// `rowIndex` of the answer. Only for the log: the web page counts it for its own columns.
    pub row_index: Option<u64>,
    /// The text of the answer (`Shorts`).
    pub title: String,
    pub cards: Vec<Short>,
}

/// The cards of one page of a Shorts shelf (REQ-YT-202 (a)).
pub const SHORTS_PAGE: usize = 5;

/// The pages of a Shorts shelf of `n` cards shown. 0 cards: 0 pages.
pub fn shorts_pages(n: usize) -> usize {
    n.div_ceil(SHORTS_PAGE)
}

/// The cards of page `page` (from 0) of `n` cards: 5 each, the last page may have fewer.
pub fn shorts_range(n: usize, page: usize) -> std::ops::Range<usize> {
    let start = (page * SHORTS_PAGE).min(n);
    start..(start + SHORTS_PAGE).min(n)
}

/// One card of a Shorts shelf. It has no channel, length or age.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Short {
    pub card: Card,
    /// The text of the badge (`New`). Empty: no badge.
    pub badge: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// The helper is missing or failed. No request was sent.
    NotInstalled,
    /// The page needs the login (subscriptions, playlists). No request was sent.
    NotLoggedIn,
    Network,
    Http(u16),
    /// The answer is not as expected. The value is the failed field.
    ProtocolChanged(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotInstalled => f.write_str(NOT_INSTALLED_MSG),
            Error::NotLoggedIn => f.write_str("youtube: needs a login (run `omniplay login youtube`)"),
            Error::Network => f.write_str("youtube: network error"),
            Error::Http(c) => write!(f, "youtube: http {c}"),
            Error::ProtocolChanged(field) => write!(f, "youtube: unexpected response, field {field}"),
        }
    }
}

impl std::error::Error for Error {}

pub type Res<T> = Result<T, Error>;

/// YouTube has no profiles (REQ-YT-040).
pub fn profiles() -> Result<Vec<Profile>, ProfileError> {
    Err(ProfileError::Unsupported)
}

/// YouTube has no profiles (REQ-YT-040).
pub fn switch_profile(_id: &str, _pin: Option<Secret>) -> Result<(), ProfileError> {
    Err(ProfileError::Unsupported)
}

/// How the catalog reaches the service. No `Debug`: the cookie is in here.
pub struct Config {
    /// `https://www.youtube.com` in production, a fake server in tests.
    pub base_url: String,
    /// The helper that prints the User-Agent and `clientVersion` with `--client-info`.
    pub helper: PathBuf,
    /// The value of the `Cookie` header. None: the anonymous mode (REQ-YT-095): no `Cookie` and
    /// no `Authorization` in any request.
    pub cookie: Option<String>,
}

impl Config {
    /// The production setting: the saved login cookie and the helper next to the executable.
    pub fn production() -> Config {
        let cookie = std::fs::read_to_string(crate::youtube_login::cookies_file())
            .ok()
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty());
        Config {
            base_url: ORIGIN.to_string(),
            helper: crate::youtube_bg::helper_path(),
            cookie,
        }
    }
}

type Log = Arc<dyn Fn(&str) + Send + Sync>;

static T0: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// Seconds since the first call (REQ-YT-100). The browse window calls it at start, so the value
/// is the time from the start of browse. Another caller (`yt-play`) gets the time of the first
/// log line as the start.
pub fn t_s() -> f64 {
    T0.get_or_init(std::time::Instant::now).elapsed().as_secs_f64()
}

/// One load-step line (REQ-YT-100): `youtube load page=<home|search> step=<name> t=<s>`.
pub fn load_line(page: &str, step: &str) -> String {
    format!("youtube load page={page} step={step} t={:.3}", t_s())
}

pub struct Catalog {
    cfg: Config,
    info: Mutex<Option<ClientInfo>>,
    agent: ureq::Agent,
    log: Log,
    /// `visitorData` of the first answer that has one; later requests send it.
    visitor: Mutex<Option<String>>,
    /// The last `watch` answer, so `related` of the same video sends no second request.
    last_watch: Mutex<Option<(String, WatchInfo)>>,
    /// At most one comment request at a time.
    comment_gate: Mutex<()>,
}

impl Catalog {
    pub fn new(cfg: Config) -> Catalog {
        Catalog::with_log(cfg, Arc::new(|l: &str| eprintln!("{l}")))
    }

    pub fn with_log(cfg: Config, log: Log) -> Catalog {
        let agent = ureq::AgentBuilder::new().timeout(REQUEST_TIMEOUT).build();
        log(if cfg.cookie.is_some() { "youtube mode=login" } else { "youtube mode=anon" });
        Catalog { cfg, info: Mutex::new(None), agent, log, visitor: Mutex::new(None), last_watch: Mutex::new(None), comment_gate: Mutex::new(()) }
    }

    /// Runs the helper before the first request (TD-YT-YTBG-PREWARM). No request is sent. A
    /// failure is only logged and nothing is kept: the first request runs the helper again.
    pub fn prewarm(&self) {
        let _ = self.client_info(None);
    }

    /// The home recommendations (REQ-YT-042).
    ///
    /// Without a recommendation (the anonymous home can be a `feedNudgeRenderer` only, or have no
    /// card) the page has `nudge` set and no other request is sent: the service answers the
    /// trending page with 400 (Y-ANON qa).
    pub fn home(&self) -> Res<CardPage> {
        let body = self.send_page(Some("home"), Kind::Home, json!({ "browseId": BROWSE_HOME }))?;
        let root = parse(&body)?;
        let mut page = cards_page_of(&root, &body, Kind::Home, false, &self.log)?;
        page.chips = chips_of(&root);
        let selected = page.chips.iter().position(|c| c.selected).map_or("none".to_string(), |i| i.to_string());
        (self.log)(&format!("youtube chips n={} selected={selected}", page.chips.len()));
        self.load(Some("home"), "parsed");
        if !page.cards.is_empty() || !page.shorts.is_empty() || page.history_off || !(self.cfg.cookie.is_none() || page.logged_out) {
            return Ok(page);
        }
        (self.log)(&format!("youtube home fallback={}", if body.contains("feedNudgeRenderer") { "nudge" } else { "empty" }));
        page.nudge = true;
        Ok(page)
    }

    /// The home cards of a chip (REQ-YT-130): `token` is its `Chip::token`. They replace the
    /// cards of the home. The answer has no chip bar.
    pub fn chip(&self, token: &str) -> Res<CardPage> {
        let body = self.send(Kind::Home, json!({ "continuation": token }))?;
        chip_page(&body, &self.log)
    }

    /// One home `browse` request: the `loggedOut` value of the answer (Y-LOGIN-BROWSER). `None`
    /// when the answer has none. Nothing of the answer is kept or logged.
    pub fn logged_out(&self) -> Res<Option<bool>> {
        let body = self.send(Kind::Browse, json!({ "browseId": BROWSE_HOME }))?;
        let v: Value = serde_json::from_str(&body).map_err(|_| protocol("json"))?;
        Ok(logged_out(&v))
    }

    /// The videos of the subscribed channels (REQ-YT-044).
    pub fn subscriptions(&self) -> Res<CardPage> {
        self.need_login()?;
        let body = self.send(Kind::Browse, json!({ "browseId": BROWSE_SUBSCRIPTIONS }))?;
        cards_page(&body, Kind::Browse, false, &self.log)
    }

    /// Search: the term only, video cards only (REQ-YT-043).
    pub fn search(&self, term: &str) -> Res<CardPage> {
        let body = self.send_page(Some("search"), Kind::Search, json!({ "query": term }))?;
        let page = cards_page(&body, Kind::Search, true, &self.log)?;
        self.load(Some("search"), "parsed");
        Ok(page)
    }

    /// The playlists of the account (REQ-YT-045).
    pub fn playlists(&self) -> Res<Vec<PlaylistInfo>> {
        self.need_login()?;
        let body = self.send(Kind::Browse, json!({ "browseId": BROWSE_PLAYLISTS }))?;
        playlists_of(&body, &self.log).map(|p| p.lists)
    }

    /// The videos of one playlist (REQ-YT-045). `browseId` is `VL` and the playlist id.
    pub fn playlist(&self, id: &str) -> Res<CardPage> {
        self.need_login()?;
        self.channel_playlist(id)
    }

    /// `playlist` of a list on a channel page: public, so it needs no login (REQ-YT-170 (d)).
    pub fn channel_playlist(&self, id: &str) -> Res<CardPage> {
        let kind = if id.starts_with(MEMBERS_LIST_PREFIX) { Kind::Members } else { Kind::Browse };
        let body = self.send(kind, json!({ "browseId": format!("{PLAYLIST_PREFIX}{id}") }))?;
        cards_page(&body, kind, false, &self.log)
    }

    /// The top and the tabs of the channel `id` (REQ-YT-170 (b)): `browse` with the `browseId` only.
    pub fn channel(&self, id: &str) -> Res<ChannelInfo> {
        let body = self.send(Kind::Channel, json!({ "browseId": id }))?;
        let info = channel_of(&parse(&body)?)?;
        let tabs: Vec<&str> = info.tabs.iter().map(|t| t.kind.path()).collect();
        (self.log)(&format!("[youtube] channel tabs=[{}] facts={} subscribed={}", tabs.join(","), info.facts.len(), info.subscribed));
        Ok(info)
    }

    fn channel_tab(&self, tab: &ChannelTab) -> Res<String> {
        self.send(Kind::Channel, json!({ "browseId": tab.browse_id, "params": tab.params }))
    }

    /// The first page of the videos tab `tab` (REQ-YT-173). `next_page` gives the next one.
    pub fn channel_videos(&self, tab: &ChannelTab) -> Res<CardPage> {
        cards_page(&self.channel_tab(tab)?, Kind::Channel, false, &self.log)
    }

    /// The first page of the playlists tab `tab` (REQ-YT-172).
    pub fn channel_playlists(&self, tab: &ChannelTab) -> Res<PlaylistPage> {
        playlists_of(&self.channel_tab(tab)?, &self.log)
    }

    /// The next page of playlists.
    pub fn more_playlists(&self, next: &Continuation) -> Res<PlaylistPage> {
        playlists_of(&self.send(next.kind, json!({ "continuation": next.token }))?, &self.log)
    }

    /// The recommended videos of a video (REQ-YT-046).
    /// The cards come from the last `watch` of the same video, or from a new `watch`.
    pub fn related(&self, video_id: &str) -> Res<CardPage> {
        let cached = self.last_watch.lock().unwrap_or_else(|e| e.into_inner()).as_ref().filter(|(id, _)| id == video_id).map(|(_, w)| w.related.clone());
        match cached {
            Some(page) => Ok(page),
            None => self.watch(video_id).map(|w| w.related),
        }
    }

    /// Description, chapters, related cards and the comment token of a video: one `next`
    /// request (REQ-YT-071).
    pub fn watch(&self, video_id: &str) -> Res<WatchInfo> {
        self.watch_in(video_id, None)
    }

    /// `watch` of a video opened from the playlist `playlist`: the request has its `playlistId`
    /// and the answer has the playlist panel (REQ-YT-092).
    pub fn watch_in(&self, video_id: &str, playlist: Option<&str>) -> Res<WatchInfo> {
        let body = match playlist {
            Some(l) => self.send(Kind::Next, json!({ "videoId": video_id, "playlistId": l }))?,
            None => self.send(Kind::Next, json!({ "videoId": video_id }))?,
        };
        let mut info = watch_of(&body, &self.log)?;
        // All the videos of a members only list are for members, with or without a badge (REQ-YT-190 (c)).
        if let Some(p) = &mut info.playlist
            && playlist.is_some_and(|l| l.starts_with(MEMBERS_LIST_PREFIX))
        {
            p.items.iter_mut().for_each(|i| i.members_only = true);
        }
        (self.log)(&format!(
            "[youtube] watch chapters={} related={} comments={}",
            info.chapters.len(),
            info.related.cards.len(),
            if info.comments.is_some() { "有" } else { "無" }
        ));
        *self.last_watch.lock().unwrap_or_else(|e| e.into_inner()) = Some((video_id.to_string(), info.clone()));
        Ok(info)
    }

    /// One page of top level comments. Replies are not loaded. The caller sends the first token
    /// only when the user opens the comments and the next one at the end of the list
    /// (REQ-YT-072).
    pub fn comments(&self, token: &str) -> Res<CommentPage> {
        let _gate = self.comment_gate.lock().unwrap_or_else(|e| e.into_inner());
        let body = self.send(Kind::Next, json!({ "continuation": token }))?;
        let page = comments_of(&body)?;
        (self.log)(&format!("[youtube] comments page n={} more={}", page.comments.len(), if page.next.is_some() { "有" } else { "無" }));
        Ok(page)
    }

    /// The next page of `page`. None, and no request, when `page` has no token (REQ-YT-046).
    pub fn next_page(&self, page: &CardPage) -> Res<Option<CardPage>> {
        let Some(c) = &page.next else { return Ok(None) };
        let body = self.send(c.kind, json!({ "continuation": c.token }))?;
        cards_page(&body, c.kind, c.kind == Kind::Search, &self.log).map(Some)
    }

    /// Subscriptions and playlists need the login: in the anonymous mode no request is sent
    /// (REQ-YT-095).
    fn need_login(&self) -> Res<()> {
        if self.cfg.cookie.is_some() { Ok(()) } else { Err(Error::NotLoggedIn) }
    }

    /// The page identity: the helper runs once, the values stay in memory (REQ-YT-047).
    fn remember_visitor(&self, body: Option<&Value>) {
        let mut slot = self.visitor.lock().unwrap_or_else(|e| e.into_inner());
        if slot.is_some() {
            return;
        }
        if let Some(v) = body {
            *slot = v.pointer("/responseContext/visitorData").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string);
        }
    }

    fn load(&self, page: Option<&str>, step: &str) {
        if let Some(p) = page {
            (self.log)(&load_line(p, step));
        }
    }

    fn client_info(&self, page: Option<&str>) -> Res<ClientInfo> {
        let mut slot = self.info.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(info) = slot.as_ref() {
            return Ok(info.clone());
        }
        let cfg = youtube_bg::Config { program: self.cfg.helper.clone(), ..youtube_bg::Config::default() };
        self.load(page, "ytbg-start");
        let info = youtube_bg::client_info_with(&cfg).map_err(|e| {
            (self.log)(&format!("[youtube] helper failed: {e}"));
            Error::NotInstalled
        })?;
        self.load(page, "client-info");
        // The browse path asks for no PO token, so this step has no wait: same time as the line above.
        self.load(page, "po-token");
        *slot = Some(info.clone());
        Ok(info)
    }

    fn send(&self, kind: Kind, body: Value) -> Res<String> {
        self.send_page(None, kind, body)
    }

    /// `page`: `home` or `search` for the load-step lines (REQ-YT-100), else no such line.
    fn send_page(&self, page: Option<&str>, kind: Kind, mut body: Value) -> Res<String> {
        let ClientInfo { user_agent: ua, client_version, visitor_data } = self.client_info(page)?;
        let client_version = client_version.ok_or_else(|| protocol("clientVersion"))?;
        let cookie = self.cfg.cookie.as_deref();
        // The first request already has the page's `visitorData` from the helper; a later answer
        // fills the slot only when the helper gave none.
        let visitor = self.visitor.lock().unwrap_or_else(|e| e.into_inner()).clone().or(visitor_data);
        let (headers, context) = identity(&client_version, visitor.as_deref(), cookie, now_s());
        body["context"] = context;
        let url = format!("{}{}?prettyPrint=false", self.cfg.base_url, kind.path());
        let mut req = self.agent.post(&url).set("User-Agent", &ua);
        if let Some(c) = cookie {
            req = req.set("Cookie", c);
        }
        for (k, v) in &headers {
            req = req.set(k, v);
        }
        let path = kind.path();
        self.load(page, "request");
        match req.send_string(&body.to_string()) {
            Ok(r) => {
                (self.log)(&format!("[youtube] http path={path} status={}", r.status()));
                let text = r.into_string().map_err(|e| {
                    (self.log)(&format!("[youtube] http path={path} body read failed kind={:?}", e.kind()));
                    Error::Network
                })?;
                self.load(page, "response");
                let parsed = serde_json::from_str::<Value>(&text).ok();
                self.remember_visitor(parsed.as_ref());
                // A logged-in answer (`loggedOut` is not true): the last check time of the account
                // hub. The anonymous mode and a `loggedOut` answer write nothing (decision 209).
                if cookie.is_some() && parsed.as_ref().is_some_and(|v| !signed_out(v)) {
                    crate::login_lastok::record(crate::service::ServiceId::YouTube);
                }
                Ok(text)
            }
            Err(ureq::Error::Status(code, _)) => {
                (self.log)(&format!("[youtube] http path={path} status={code}"));
                Err(Error::Http(code))
            }
            Err(ureq::Error::Transport(t)) => {
                (self.log)(&format!("[youtube] http path={path} transport failed kind={:?}", t.kind()));
                Err(Error::Network)
            }
        }
    }
}

fn now_s() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn cookie_value<'a>(cookie: &'a str, name: &str) -> Option<&'a str> {
    cookie.split(';').filter_map(|p| p.split_once('=')).find(|(n, _)| n.trim() == name).map(|(_, v)| v.trim()).filter(|v| !v.is_empty())
}

/// The `Authorization` value of the web page: `SAPISIDHASH <t>_<sha1 of "<t> <SAPISID> <origin>">`,
/// and, when the cookie has `__Secure-1PAPISID` and `__Secure-3PAPISID`, `SAPISID1PHASH` and
/// `SAPISID3PHASH` in the same value, space separated. None when the cookie has no `SAPISID`.
fn authorization(cookie: &str, now: u64) -> Option<String> {
    let hash = |sid: &str| {
        let digest = Sha1::digest(format!("{now} {sid} {ORIGIN}").as_bytes());
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        format!("{now}_{hex}")
    };
    let p3 = cookie_value(cookie, "__Secure-3PAPISID");
    let sid = cookie_value(cookie, "SAPISID").or(p3)?;
    let mut out = format!("SAPISIDHASH {}", hash(sid));
    if let (Some(p1), Some(p3)) = (cookie_value(cookie, "__Secure-1PAPISID"), p3) {
        out.push_str(&format!(" SAPISID1PHASH {} SAPISID3PHASH {}", hash(p1), hash(p3)));
    }
    Some(out)
}

/// The one place that makes the request identity, as `youtube_play.rs` does for `player`: the
/// headers (without `User-Agent` and `Cookie`) and the `context` of the body. `visitor` is the
/// page's `visitorData`, when known.
pub(crate) fn identity(client_version: &str, visitor: Option<&str>, cookie: Option<&str>, now: u64) -> (Vec<(&'static str, String)>, Value) {
    let mut client = json!({"clientName": "WEB", "clientVersion": client_version, "hl": "zh-TW"});
    let mut h = vec![
        ("Content-Type", "application/json".to_string()),
        ("Origin", ORIGIN.to_string()),
        ("X-Origin", ORIGIN.to_string()),
        ("X-Youtube-Client-Name", "1".to_string()),
        ("X-Youtube-Client-Version", client_version.to_string()),
    ];
    if let Some(v) = visitor {
        client["visitorData"] = json!(v);
        h.push(("X-Goog-Visitor-Id", v.to_string()));
    }
    if let Some(auth) = cookie.and_then(|c| authorization(c, now)) {
        h.push(("X-Goog-AuthUser", "0".to_string()));
        h.push(("Authorization", auth));
    }
    (h, json!({ "client": client }))
}

fn protocol(field: &str) -> Error {
    Error::ProtocolChanged(field.to_string())
}

/// The card renderers.
const NAMES: [&str; 8] = [
    "videoRenderer",
    "compactVideoRenderer",
    "playlistVideoRenderer",
    "gridVideoRenderer",
    "gridPlaylistRenderer",
    "playlistRenderer",
    "lockupViewModel",
    "shortsLockupViewModel",
];

/// The renderers. An array keeps its order; the keys of an object come in alphabetical order, not
/// in the order of the answer (`serde_json` without `preserve_order`). A renderer is not searched
/// inside. Nor is an `adSlotRenderer`: a card in it is an ad (REQ-YT-066 (i)).
fn collect<'a>(v: &'a Value, keys: &[&str], out: &mut Vec<(&'static str, &'a Value)>) {
    match v {
        Value::Object(m) => {
            for (k, child) in m {
                match NAMES.iter().find(|n| **n == k.as_str()).filter(|n| keys.contains(n)) {
                    Some(n) => out.push((n, child)),
                    None if k == "adSlotRenderer" => {}
                    None => collect(child, keys, out),
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|c| collect(c, keys, out)),
        _ => {}
    }
}

/// The token of the next page of a card list: the `continuationItemRenderer` in the same array as
/// the cards (or as the sections with the cards). With more than one such array, the one with the
/// most cards; a card counts for the nearest array only. An array without a card gives its token
/// when no other array has one, so an empty page can go on. The tokens of the filter chips, of the
/// header and of the search filters are not read.
fn grid_token(root: &Value) -> Option<String> {
    const NOT_A_LIST: [&str; 4] = ["header", "subMenu", "feedFilterChipBarRenderer", "chipCloudChipRenderer"];
    /// The number of cards under `v` that no array with a token took.
    fn walk(v: &Value, best: &mut Option<(u32, String)>) -> u32 {
        match v {
            Value::Object(m) => m
                .iter()
                .filter(|(k, _)| !NOT_A_LIST.contains(&k.as_str()))
                .map(|(k, c)| if NAMES.contains(&k.as_str()) { 1 } else { walk(c, best) })
                .sum(),
            Value::Array(a) => {
                let cards = a.iter().map(|c| walk(c, best)).sum();
                let Some(token) = a.iter().rev().find_map(|i| i.get("continuationItemRenderer").and_then(last_token)) else { return cards };
                if best.as_ref().is_none_or(|(n, _)| cards > *n) {
                    *best = Some((cards, token));
                }
                0
            }
            _ => 0,
        }
    }
    let mut best = None;
    walk(root, &mut best);
    best.map(|(_, token)| token)
}

/// The last continuation token under `v`. Only for the inside of a `continuationItemRenderer` or
/// of a section with one token: the keys of an object are in alphabetical order, so "last" says
/// nothing about the place in a whole answer.
fn last_token(v: &Value) -> Option<String> {
    fn walk(v: &Value, found: &mut Option<String>) {
        match v {
            Value::Object(m) => {
                if let Some(t) = m.get("continuationCommand").and_then(|c| c.get("token")).and_then(Value::as_str) {
                    *found = Some(t.to_string());
                }
                m.values().for_each(|c| walk(c, found));
            }
            Value::Array(a) => a.iter().for_each(|c| walk(c, found)),
            _ => {}
        }
    }
    let mut found = None;
    walk(v, &mut found);
    found
}

/// A text object: `simpleText`, or the `runs` joined.
fn text(v: &Value) -> Option<String> {
    if let Some(s) = v.get("simpleText").and_then(Value::as_str) {
        return Some(s.to_string());
    }
    let runs = v.get("runs")?.as_array()?;
    runs.iter().map(|r| r.get("text").and_then(Value::as_str)).collect::<Option<Vec<_>>>().map(|p| p.concat())
}

/// `1:02:03` or `12:34` as seconds.
fn clock(s: &str) -> Option<u64> {
    let mut total = 0u64;
    for part in s.trim().split(':') {
        total = total.checked_mul(60)?.checked_add(part.parse::<u64>().ok()?)?;
    }
    Some(total)
}

/// `s` in pieces: a timestamp `m:ss` or `h:mm:ss` is a `Time`, the rest is `Text`. The pieces
/// joined are `s`. A clock-like text inside a word, a number or a URL is not a timestamp.
pub fn text_parts(s: &str) -> Vec<TextPart> {
    let b = s.as_bytes();
    let digit = |i: usize| b.get(i).is_some_and(u8::is_ascii_digit);
    // The end of the timestamp that starts at `start`.
    let time_end = |start: usize| -> Option<usize> {
        let mut i = start;
        while digit(i) {
            i += 1;
        }
        if !(1..=3).contains(&(i - start)) {
            return None;
        }
        let mut groups = 0;
        while b.get(i) == Some(&b':') && digit(i + 1) {
            if !(digit(i + 2) && b[i + 1] < b'6') || digit(i + 3) {
                return None;
            }
            i += 3;
            groups += 1;
        }
        ((1..=2).contains(&groups) && !b.get(i).is_some_and(u8::is_ascii_alphabetic)).then_some(i)
    };
    let mut out = Vec::new();
    let (mut from, mut i) = (0, 0);
    while i < b.len() {
        if !digit(i) {
            i += 1;
            continue;
        }
        let free = i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b":./=_".contains(&b[i - 1]));
        match time_end(i).filter(|_| free).and_then(|end| Some((end, clock(&s[i..end])?))) {
            Some((end, secs)) => {
                if from < i {
                    out.push(TextPart::Text(s[from..i].to_string()));
                }
                out.push(TextPart::Time { text: s[i..end].to_string(), secs });
                (from, i) = (end, end);
            }
            None => {
                while digit(i) {
                    i += 1;
                }
            }
        }
    }
    if from < s.len() {
        out.push(TextPart::Text(s[from..].to_string()));
    }
    out
}

/// The thumbnail of an old renderer (`best_image`).
fn thumbnail(r: &Value) -> Option<String> {
    best_image(r.pointer("/thumbnail/thumbnails")?)
}

/// Of a list of pictures: the widest one that is at most 720 wide; the smallest when all are wider.
fn best_image(list: &Value) -> Option<String> {
    let list = list.as_array()?;
    let mut items: Vec<(u64, &str)> = Vec::new();
    for t in list {
        items.push((t.get("width")?.as_u64()?, t.get("url")?.as_str()?));
    }
    let best = items.iter().filter(|(w, _)| *w <= THUMB_MAX_WIDTH).max_by_key(|(w, _)| *w).or_else(|| items.iter().min_by_key(|(w, _)| *w))?;
    Some(best.1.to_string())
}

/// `browseEndpoint.browseId` of the endpoint at `path`, when it is a channel.
fn channel_at(v: &Value, path: &str) -> Option<String> {
    let id = v.pointer(path)?.pointer("/browseEndpoint/browseId")?.as_str()?;
    id.starts_with(CHANNEL_PREFIX).then(|| id.to_string())
}

/// The channel of a text with links (`runs`): the first one that has a channel.
fn channel_of_runs(v: &Value) -> Option<String> {
    v.get("runs")?.as_array()?.iter().find_map(|r| channel_at(r, "/navigationEndpoint"))
}

/// The channel of an old renderer: the link of its name, or of its picture (a video of more than
/// one channel has a dialog on the name).
fn card_channel(r: &Value) -> Option<String> {
    ["ownerText", "longBylineText", "shortBylineText"]
        .iter()
        .find_map(|k| channel_of_runs(r.get(*k)?))
        .or_else(|| channel_at(r, "/channelThumbnailSupportedRenderers/channelThumbnailWithLinkRenderer/navigationEndpoint"))
}

/// The channel of a video lockup: the link of its picture, or of its name.
fn lockup_channel(r: &Value) -> Option<String> {
    let meta = r.pointer("/metadata/lockupMetadataViewModel")?;
    channel_at(meta, "/image/decoratedAvatarViewModel/rendererContext/commandContext/onTap/innertubeCommand").or_else(|| {
        let runs = meta.pointer("/metadata/contentMetadataViewModel/metadataRows/0/metadataParts/0/text/commandRuns")?;
        runs.as_array()?.iter().find_map(|c| channel_at(c, "/onTap/innertubeCommand"))
    })
}

/// The drawn size of the channel picture of a card (REQ-YT-183).
pub const CARD_AVATAR: u64 = 36;

/// The channel picture of a video lockup: of its sources the one with the width nearest to
/// `CARD_AVATAR` (qa `docs/qa/Y-HOME-AVATAR-OBS.md`: there is one, 68 wide).
fn lockup_avatar(r: &Value) -> Option<String> {
    let list = r.pointer("/metadata/lockupMetadataViewModel/image/decoratedAvatarViewModel/avatar/avatarViewModel/image/sources")?.as_array()?;
    list.iter()
        .filter_map(|t| Some((t.get("width").and_then(Value::as_u64).unwrap_or(0), t.get("url")?.as_str().filter(|u| !u.is_empty())?)))
        .min_by_key(|(w, _)| w.abs_diff(CARD_AVATAR))
        .map(|(_, u)| u.to_string())
}

#[derive(Default)]
struct Skipped {
    live: u32,
    shorts: u32,
    members: u32,
}

enum Class {
    Video,
    Live,
    Shorts,
}

/// The `metadataBadgeRenderer` styles of `badges` (the `videoRenderer` family, the watch page title).
fn badge_styles(r: &Value) -> impl Iterator<Item = &str> {
    r.get("badges").and_then(Value::as_array).into_iter().flatten().filter_map(|b| b.pointer("/metadataBadgeRenderer/style")?.as_str())
}

/// A video for members of the channel only (REQ-YT-190), by the badge style in both formats. The
/// badge text is in the language of the page, so it is not read.
fn members_only(r: &Value) -> bool {
    let rows = r.pointer("/metadata/lockupMetadataViewModel/metadata/contentMetadataViewModel/metadataRows").and_then(Value::as_array);
    let mut lockup = rows.into_iter().flatten().filter_map(|row| row.get("badges")?.as_array()).flatten();
    lockup.any(|b| b.pointer("/badgeViewModel/badgeStyle").and_then(Value::as_str) == Some("BADGE_MEMBERS_ONLY")) || badge_styles(r).any(|s| s == "BADGE_STYLE_TYPE_MEMBERS_ONLY")
}

/// The shelf links to the members only list of a channel, so all its cards are for members
/// (REQ-YT-190 (c)). Logged in, these cards have no members badge.
fn members_shelf(shelf: &Value) -> bool {
    let id = shelf.pointer("/endpoint/browseEndpoint/browseId").and_then(Value::as_str);
    id.and_then(|i| i.strip_prefix(PLAYLIST_PREFIX)).is_some_and(|i| i.starts_with(MEMBERS_LIST_PREFIX))
}

/// Live or Shorts (REQ-YT-041). Checked on the badges, the overlays and the link.
fn classify(r: &Value) -> Class {
    let overlay_styles: Vec<&str> = r
        .get("thumbnailOverlays")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|o| o.get("thumbnailOverlayTimeStatusRenderer")?.get("style")?.as_str()).collect())
        .unwrap_or_default();
    let url = r
        .get("navigationEndpoint")
        .and_then(|n| n.get("commandMetadata")?.get("webCommandMetadata")?.get("url")?.as_str())
        .unwrap_or("");
    if overlay_styles.contains(&"SHORTS") || url.starts_with("/shorts/") || r.get("navigationEndpoint").is_some_and(|n| n.get("reelWatchEndpoint").is_some()) {
        Class::Shorts
    } else if overlay_styles.iter().any(|s| matches!(*s, "LIVE" | "UPCOMING")) || badge_styles(r).any(|s| s == "BADGE_STYLE_TYPE_LIVE_NOW") {
        Class::Live
    } else {
        Class::Video
    }
}

/// The watched percent in a list of thumbnail overlays: the first of `paths` that an overlay has.
fn percent(overlays: Option<&Value>, paths: &[&str]) -> Option<u8> {
    let found = overlays?.as_array()?.iter().find_map(|o| paths.iter().find_map(|p| o.pointer(p)?.as_u64()))?;
    Some(found.min(100) as u8)
}

fn card(r: &Value) -> Res<Card> {
    let str_field = |v: Option<&Value>, name: &str| -> Res<String> {
        v.and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string).ok_or_else(|| protocol(name))
    };
    let video_id = str_field(r.get("videoId"), "videoId")?;
    let title = r.get("title").and_then(text).ok_or_else(|| protocol("title"))?;
    let channel = ["ownerText", "longBylineText", "shortBylineText"]
        .iter()
        .find_map(|k| r.get(*k).and_then(text))
        .ok_or_else(|| protocol("channel"))?;
    let length = r.get("lengthText").and_then(text).ok_or_else(|| protocol("lengthText"))?;
    let length_secs = clock(&length).ok_or_else(|| protocol("lengthText"))?;
    let thumbnail = thumbnail(r).ok_or_else(|| protocol("thumbnail"))?;
    let views = ["viewCountText", "shortViewCountText"].iter().find_map(|k| r.get(*k).and_then(text)).unwrap_or_default();
    let published = r.get("publishedTimeText").and_then(text).unwrap_or_default();
    let resume_secs = r.pointer("/navigationEndpoint/watchEndpoint/startTimeSeconds").and_then(Value::as_u64);
    // `isWatched` without a percent gives no bar (REQ-YT-161), so it is not read.
    let progress_pct = percent(r.get("thumbnailOverlays"), &["/thumbnailOverlayResumePlaybackRenderer/percentDurationWatched"]);
    Ok(Card { video_id, title, channel, channel_id: card_channel(r), length_secs, thumbnail, views, published, resume_secs, progress_pct, avatar: None, members_only: members_only(r) })
}

/// The number of grid items (`richItemRenderer`) that are not an ad slot or a Short (the service
/// answered with nothing to read, not a format change).
fn unread_items(v: &Value) -> u32 {
    match v {
        Value::Object(m) => m
            .iter()
            .map(|(k, c)| {
                let item = k == "richItemRenderer" && c.get("content").and_then(Value::as_object).is_some_and(|o| !["adSlotRenderer", "reelItemRenderer", "shortsLockupViewModel"].iter().any(|k| o.contains_key(*k)));
                u32::from(item) + unread_items(c)
            })
            .sum(),
        Value::Array(a) => a.iter().map(unread_items).sum(),
        _ => 0,
    }
}

enum LockupKind {
    Video,
    /// A playlist, a mix or another kind: the `contentType` name.
    Other(String),
}

fn lockup_kind(r: &Value) -> LockupKind {
    match r.get("contentType").and_then(Value::as_str) {
        Some("LOCKUP_CONTENT_TYPE_VIDEO") => LockupKind::Video,
        Some(k) => LockupKind::Other(k.to_string()),
        None => LockupKind::Other("none".to_string()),
    }
}

/// The badge texts of the thumbnail overlays of a lockup, with their styles.
fn lockup_badges(r: &Value) -> Vec<(&str, &str)> {
    r.pointer("/contentImage/thumbnailViewModel/overlays")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .flat_map(|o| o.pointer("/thumbnailBottomOverlayViewModel/badges").and_then(Value::as_array).into_iter().flatten())
        .filter_map(|b| {
            let b = b.get("thumbnailBadgeViewModel")?;
            Some((b.get("text").and_then(Value::as_str).unwrap_or(""), b.get("badgeStyle").and_then(Value::as_str).unwrap_or("")))
        })
        .collect()
}

/// A live video has a live badge and no length.
fn classify_lockup(r: &Value) -> Class {
    if lockup_badges(r).iter().any(|(_, st)| st.contains("LIVE")) { Class::Live } else { Class::Video }
}

/// The text of `metadataRows[row].metadataParts[part]`.
fn lockup_part(r: &Value, row: usize, part: usize) -> Option<String> {
    r.pointer(&format!("/metadata/lockupMetadataViewModel/metadata/contentMetadataViewModel/metadataRows/{row}/metadataParts/{part}/text/content"))
        .and_then(Value::as_str)
        .map(str::to_string)
}

/// The row of a channel page card with the views and the age: the first one with 2 parts, else the
/// last one. A video of more than one channel has the names in a row above it.
fn channel_stats_row(r: &Value) -> usize {
    let rows = r.pointer("/metadata/lockupMetadataViewModel/metadata/contentMetadataViewModel/metadataRows").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
    let parts = |v: &Value| v.get("metadataParts").and_then(Value::as_array).map_or(0, Vec::len);
    rows.iter().position(|v| parts(v) >= 2).unwrap_or(rows.len().saturating_sub(1))
}

/// A video card of a `lockupViewModel` (the web page format of the home, subscriptions and
/// related lists). The fields are the same five as `card`. `on_channel`: a card of a channel page,
/// which has no channel name (REQ-YT-173).
fn card_of_lockup(r: &Value, on_channel: bool) -> Res<Card> {
    let video_id = r.get("contentId").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string).ok_or_else(|| protocol("videoId"))?;
    let title = r
        .pointer("/metadata/lockupMetadataViewModel/title/content")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .ok_or_else(|| protocol("title"))?;
    let (channel, channel_id, stats) = if on_channel {
        (String::new(), None, channel_stats_row(r))
    } else {
        (lockup_part(r, 0, 0).ok_or_else(|| protocol("channel"))?, lockup_channel(r), 1)
    };
    let length_secs = lockup_badges(r).iter().find_map(|(t, _)| clock(t)).ok_or_else(|| protocol("lengthText"))?;
    let sources = r.pointer("/contentImage/thumbnailViewModel/image/sources").and_then(Value::as_array).ok_or_else(|| protocol("thumbnail"))?;
    let mut items: Vec<(u64, &str)> = Vec::new();
    for t in sources {
        items.push((t.get("width").and_then(Value::as_u64).unwrap_or(0), t.get("url").and_then(Value::as_str).ok_or_else(|| protocol("thumbnail"))?));
    }
    let best = items.iter().filter(|(w, _)| *w <= THUMB_MAX_WIDTH).max_by_key(|(w, _)| *w).or_else(|| items.iter().min_by_key(|(w, _)| *w)).ok_or_else(|| protocol("thumbnail"))?;
    let thumbnail = best.1.to_string();
    let views = lockup_part(r, stats, 0).unwrap_or_default();
    let published = lockup_part(r, stats, 1).unwrap_or_default();
    let resume_secs = r.pointer("/rendererContext/commandContext/onTap/innertubeCommand/watchEndpoint/startTimeSeconds").and_then(Value::as_u64);
    // The service puts the bar inside the bottom overlay (qa `docs/qa/YT-RESUME-OBS.md` section 3).
    let progress_pct = percent(
        r.pointer("/contentImage/thumbnailViewModel/overlays"),
        &["/thumbnailBottomOverlayViewModel/progressBar/thumbnailOverlayProgressBarViewModel/startPercent", "/thumbnailOverlayProgressBarViewModel/startPercent"],
    );
    Ok(Card { video_id, title, channel, channel_id, length_secs, thumbnail, views, published, resume_secs, progress_pct, avatar: lockup_avatar(r), members_only: members_only(r) })
}

/// Cards of an answer. `video_only`: only `videoRenderer` counts (search, REQ-YT-043).
fn cards_page(body: &str, kind: Kind, video_only: bool, log: &Log) -> Res<CardPage> {
    cards_page_of(&parse(body)?, body, kind, video_only, log)
}

fn parse(body: &str) -> Res<Value> {
    serde_json::from_str(body).map_err(|_| protocol("response"))
}

/// `cards_page` of the parsed `body`.
fn cards_page_of(root: &Value, body: &str, kind: Kind, video_only: bool, log: &Log) -> Res<CardPage> {
    let token = grid_token(root);
    log_shape(root, token.is_some(), log);
    let page = cards_of(root, kind, video_only, log, token)?;
    Ok(with_state(page, root, body, log))
}

/// `page` with the `loggedOut` and watch history signals of its answer.
fn with_state(mut page: CardPage, root: &Value, body: &str, log: &Log) -> CardPage {
    if signed_out(root) {
        log("[youtube] service=youtube logged_out=1");
        page.logged_out = true;
    }
    page.history_off = page.cards.is_empty() && HISTORY_OFF_TEXTS.iter().any(|t| body.contains(t));
    page
}

/// The chips of the home answer (REQ-YT-130), in order. One without a text is dropped. Empty: the
/// answer has no chip bar (a new visitor), which is no error.
fn chips_of(root: &Value) -> Vec<Chip> {
    let bars = all(root, "feedFilterChipBarRenderer");
    let list = bars.first().and_then(|b| b.get("contents")).and_then(Value::as_array);
    list.into_iter()
        .flatten()
        .filter_map(|c| {
            let c = c.get("chipCloudChipRenderer")?;
            Some(Chip {
                text: text(c.get("text")?).filter(|t| !t.is_empty())?,
                token: str_at(c, &["navigationEndpoint", "continuationCommand", "token"]).map(str::to_string),
                selected: c.get("isSelected").and_then(Value::as_bool) == Some(true),
            })
        })
        .collect()
}

/// The answer to a chip: the `continuationItems` of the `reloadContinuationItemsCommand` of the
/// body slot. The next page is only the `continuationItemRenderer` that is the last item; without
/// it the chip has no next page.
fn chip_page(body: &str, log: &Log) -> Res<CardPage> {
    let root = parse(body)?;
    let reloads = all(&root, "reloadContinuationItemsCommand");
    let items = reloads
        .iter()
        .find(|r| r.get("slot").and_then(Value::as_str) == Some("RELOAD_CONTINUATION_SLOT_BODY"))
        .and_then(|r| r.get("continuationItems"))
        .ok_or_else(|| protocol("reloadContinuationItemsCommand"))?;
    let token = items.as_array().and_then(|a| a.last()).and_then(|i| i.get("continuationItemRenderer")).and_then(last_token);
    log_shape(&root, token.is_some(), log);
    let page = cards_of(items, Kind::Home, false, log, token)?;
    Ok(with_state(page, &root, body, log))
}

/// Texts of the page that says the watch history is off. The request sends `hl` = `zh-TW` in
/// every call (`send`), so the answer has these texts in zh-TW only.
const HISTORY_OFF_TEXTS: [&str; 3] = ["觀看紀錄已關閉", "觀看紀錄已暫停", "已關閉觀看紀錄"];

/// The not-logged-in signal of an answer: `responseContext.mainAppWebResponseContext.loggedOut`
/// is true (REQ-YT-094). Only the boolean is read.
pub fn signed_out(root: &Value) -> bool {
    root.pointer("/responseContext/mainAppWebResponseContext/loggedOut").and_then(Value::as_bool) == Some(true)
}

/// The `loggedOut` value: the first boolean of that key.
pub(crate) fn logged_out(v: &Value) -> Option<bool> {
    match v {
        Value::Object(m) => m.get("loggedOut").and_then(Value::as_bool).or_else(|| m.values().find_map(logged_out)),
        Value::Array(a) => a.iter().find_map(logged_out),
        _ => None,
    }
}

fn count_renderers(v: &Value, counts: &mut std::collections::BTreeMap<String, u32>) {
    match v {
        Value::Object(m) => {
            for (k, c) in m {
                if k.ends_with("Renderer") || k.ends_with("ViewModel") {
                    *counts.entry(k.clone()).or_default() += 1;
                }
                count_renderers(c, counts);
            }
        }
        Value::Array(a) => a.iter().for_each(|c| count_renderers(c, counts)),
        _ => {}
    }
}

/// The names of the renderers (the 8 most frequent) under `contents`, or under the actions of a
/// next page with the names of the actions; `loggedOut`; where the next token is from. No text and
/// no token of the answer.
fn log_shape(root: &Value, next: bool, log: &Log) {
    let mut counts = std::collections::BTreeMap::new();
    let mut actions: Vec<&str> = Vec::new();
    match root.get("contents") {
        Some(c) => count_renderers(c, &mut counts),
        None => {
            let lists = ["onResponseReceivedActions", "onResponseReceivedCommands", "onResponseReceivedEndpoints"];
            for a in lists.iter().filter_map(|k| root.get(*k)?.as_array()).flatten() {
                count_renderers(a, &mut counts);
                actions.extend(a.as_object().into_iter().flat_map(|m| m.keys()).map(String::as_str).filter(|k| k.ends_with("Action") || k.ends_with("Command")));
            }
        }
    }
    let mut top: Vec<(String, u32)> = counts.into_iter().collect();
    top.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let names: Vec<String> = top.iter().take(8).map(|(k, n)| format!("{k}:{n}")).collect();
    let lo = logged_out(root).map_or("none".to_string(), |b| b.to_string());
    let from = if next { "grid" } else { "none" };
    log(&format!("[youtube] reply renderers=[{}] actions=[{}] loggedOut={lo} next_from={from}", names.join(","), actions.join(",")));
}

/// The 2:3 picture of a Shorts card, or else the one of another shape (9:16), which the page
/// crops (REQ-YT-200 (c)). The width as for the videos (REQ-YT-041).
fn short_picture(r: &Value) -> Option<String> {
    let list = r.pointer("/thumbnailViewModel/thumbnailViewModel/image/sources")?;
    let two_by_three = |s: &&Value| {
        let side = |k: &str| s.get(k).and_then(Value::as_u64).unwrap_or(0);
        let (w, h) = (side("width"), side("height"));
        w > 0 && (w * 3).abs_diff(h * 2) * 100 <= w * 3
    };
    let exact: Vec<Value> = list.as_array()?.iter().filter(two_by_three).cloned().collect();
    best_image(&Value::Array(exact)).or_else(|| best_image(list))
}

/// One Shorts card. None: no video id or no title (REQ-YT-200 (e)).
fn short(r: &Value) -> Option<Short> {
    let of = |path: &str| r.pointer(path).and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string);
    let members = members_only(r) || r.pointer("/badge/badgeViewModel/badgeStyle").and_then(Value::as_str) == Some("BADGE_MEMBERS_ONLY");
    let card = Card {
        video_id: of("/onTap/innertubeCommand/reelWatchEndpoint/videoId")?,
        title: of("/overlayMetadata/primaryText/content")?,
        channel: String::new(),
        channel_id: None,
        length_secs: 0,
        thumbnail: short_picture(r).unwrap_or_default(),
        views: of("/overlayMetadata/secondRow/metadataParts/0/text/content").unwrap_or_default(),
        published: String::new(),
        resume_secs: None,
        progress_pct: None,
        avatar: None,
        members_only: members,
    };
    Some(Short { card, badge: of("/badge/badgeViewModel/badgeText").unwrap_or_default() })
}

/// The Shorts shelves under `root`, also the ones without a card, and the card renderers in them
/// with the index of their shelf. `before` is not known yet. An `adSlotRenderer` in a shelf is not
/// read.
fn shorts_shelves(root: &Value) -> (Vec<ShortsShelf>, Vec<(usize, &Value)>) {
    let (mut shelves, mut read) = (Vec::new(), Vec::new());
    for shelf in all(root, "richShelfRenderer") {
        let items = shelf.get("contents").and_then(Value::as_array).into_iter().flatten();
        let lockups: Vec<&Value> = items.filter_map(|i| i.pointer("/richItemRenderer/content/shortsLockupViewModel")).collect();
        let cards: Vec<Short> = lockups.iter().filter_map(|r| short(r)).collect();
        read.extend(lockups.into_iter().map(|r| (shelves.len(), r)));
        let row_index = shelf.get("rowIndex").and_then(|v| v.as_u64().or_else(|| v.as_str()?.parse().ok()));
        shelves.push(ShortsShelf { before: 0, row_index, title: shelf.get("title").and_then(text).unwrap_or_default(), cards });
    }
    (shelves, read)
}

/// Cards under `root`. One card with a missing field is dropped and counted in the log. When
/// there are video items and none can be read, the first failed field is the error (REQ-YT-065).
fn cards_of(root: &Value, kind: Kind, video_only: bool, log: &Log, token: Option<String>) -> Res<CardPage> {
    let keys: &[&str] = if video_only {
        &["videoRenderer"]
    } else {
        &["videoRenderer", "compactVideoRenderer", "playlistVideoRenderer", "gridVideoRenderer", "lockupViewModel", "shortsLockupViewModel"]
    };
    let mut found = Vec::new();
    collect(root, keys, &mut found);
    let mut in_members_shelf = Vec::new();
    all(root, "shelfRenderer").into_iter().filter(|s| members_shelf(s)).for_each(|s| collect(s, keys, &mut in_members_shelf));
    let (mut shorts, in_shelves) = if kind == Kind::Home { shorts_shelves(root) } else { Default::default() };
    let members = shorts.iter().flat_map(|s| &s.cards).filter(|c| c.card.members_only).count() as u32;
    let mut skipped = Skipped { members, ..Skipped::default() };
    let mut cards = Vec::new();
    let mut dropped = 0u32;
    let mut first_error: Option<Error> = None;
    if found.is_empty() && !video_only && unread_items(root) > 0 {
        // Items, and no renderer that is known: the format changed (the log has the names).
        return Err(protocol("renderer"));
    }
    let mut other_lockups: std::collections::BTreeMap<String, u32> = std::collections::BTreeMap::new();
    for (name, r) in found {
        if let Some((k, _)) = in_shelves.iter().find(|(_, s)| std::ptr::eq(*s, r)) {
            // `found` is in the order of `contents[]`: the cards so far are before the shelf.
            shorts[*k].before = cards.len();
            continue;
        }
        let class = match name {
            "shortsLockupViewModel" => Class::Shorts,
            "lockupViewModel" => match lockup_kind(r) {
                LockupKind::Video => classify_lockup(r),
                LockupKind::Other(k) => {
                    *other_lockups.entry(k).or_default() += 1;
                    continue;
                }
            },
            _ => classify(r),
        };
        // Counted here for the log; the card stays (REQ-YT-041).
        let members = kind == Kind::Members || members_only(r) || in_members_shelf.iter().any(|(_, m)| std::ptr::eq(*m, r));
        skipped.members += u32::from(members);
        match class {
            Class::Live => skipped.live += 1,
            Class::Shorts => skipped.shorts += 1,
            Class::Video => match if name == "lockupViewModel" { card_of_lockup(r, kind == Kind::Channel) } else { card(r) } {
                Ok(c) => cards.push(Card { members_only: members, ..c }),
                Err(e) => {
                    dropped += 1;
                    first_error.get_or_insert(e);
                }
            },
        }
    }
    shorts.retain(|s| !s.cards.is_empty());
    for s in &shorts {
        // `row` is the row of the home in 2 columns (REQ-YT-180).
        let row_index = s.row_index.map_or("none".to_string(), |n| n.to_string());
        log(&format!("[youtube] shorts shelf row={} before={} row_index={row_index} cards={}", s.before.div_ceil(2), s.before, s.cards.len()));
    }
    if dropped > 0 {
        log(&format!("[youtube] catalog dropped n={dropped}"));
        if cards.is_empty() {
            return Err(first_error.unwrap_or_else(|| protocol("card")));
        }
    }
    if skipped.live + skipped.shorts + skipped.members > 0 {
        log(&format!("[youtube] catalog skipped live={} shorts={} members={}", skipped.live, skipped.shorts, skipped.members));
    }
    if !other_lockups.is_empty() {
        let kinds: Vec<String> = other_lockups.iter().map(|(k, n)| format!("{k}:{n}")).collect();
        log(&format!("[youtube] catalog skipped lockup kinds=[{}]", kinds.join(",")));
    }
    let next = token.map(|token| Continuation { kind, token });
    Ok(CardPage { cards, next, history_off: false, logged_out: false, nudge: false, chips: Vec::new(), shorts })
}

fn str_at<'a>(v: &'a Value, path: &[&str]) -> Option<&'a str> {
    path.iter().try_fold(v, |v, k| v.get(*k))?.as_str()
}

/// The value of `key` of every object under `v` that has it. An array keeps its order; the keys of
/// an object come in alphabetical order.
fn find_all<'a>(v: &'a Value, key: &str, out: &mut Vec<&'a Value>) {
    match v {
        Value::Object(m) => {
            if let Some(x) = m.get(key) {
                out.push(x);
            }
            m.values().for_each(|c| find_all(c, key, out));
        }
        Value::Array(a) => a.iter().for_each(|c| find_all(c, key, out)),
        _ => {}
    }
}

fn all<'a>(v: &'a Value, key: &str) -> Vec<&'a Value> {
    let mut out = Vec::new();
    find_all(v, key, &mut out);
    out
}

/// The description as plain text. Two shapes: the `videoSecondaryInfoRenderer` (runs, or
/// `attributedDescription`) and the structured description panel. [不確定] Paths follow the
/// public web client as read in yt-dlp's `YoutubeIE`; qa records the real answer.
fn description_of(root: &Value) -> Option<String> {
    if let Some(r) = all(root, "videoSecondaryInfoRenderer").into_iter().next() {
        if let Some(s) = r.get("attributedDescription").and_then(|d| d.get("content")).and_then(Value::as_str) {
            return Some(s.to_string());
        }
        // No description text in an existing renderer: an empty description.
        return Some(r.get("description").and_then(text).unwrap_or_default());
    }
    all(root, "attributedDescriptionBodyText").into_iter().find_map(|b| b.get("content").and_then(Value::as_str)).map(str::to_string)
}

/// Chapters: the chapter panel first, the player bar markers last. An answer can have the same
/// items again as cards in the description panel (DEF-YT-WATCH-CLIP), so only the first
/// `macroMarkersListRenderer` with items counts; without one, a repeated item counts once.
fn chapters_of(root: &Value) -> Res<Vec<Chapter>> {
    let bad = || protocol("chapters");
    const ITEM: &str = "macroMarkersListItemRenderer";
    let panel = all(root, "macroMarkersListRenderer").into_iter().map(|l| all(l, ITEM)).find(|l| !l.is_empty());
    let one_list = panel.is_some();
    let items = panel.unwrap_or_else(|| all(root, ITEM));
    if !items.is_empty() {
        let mut out: Vec<Chapter> = Vec::new();
        for i in items {
            let title = i.get("title").and_then(text).ok_or_else(bad)?;
            let start_secs = i
                .get("onTap")
                .and_then(|t| t.get("watchEndpoint")?.get("startTimeSeconds")?.as_u64())
                .or_else(|| i.get("timeDescription").and_then(text).and_then(|t| clock(&t)))
                .ok_or_else(bad)?;
            let c = Chapter { title, start_secs, thumbnail: thumbnail(i) };
            if one_list || !out.iter().any(|o| o.start_secs == c.start_secs && o.title == c.title) {
                out.push(c);
            }
        }
        return Ok(out);
    }
    all(root, "chapterRenderer")
        .into_iter()
        .map(|c| {
            let title = c.get("title").and_then(text).ok_or_else(bad)?;
            let ms = c.get("timeRangeStartMillis").and_then(|m| m.as_u64().or_else(|| m.as_str()?.parse().ok())).ok_or_else(bad)?;
            Ok(Chapter { title, start_secs: ms / 1000, thumbnail: thumbnail(c) })
        })
        .collect()
}

/// The token of the comment section: the `continuationItemRenderer` in the item section
/// `comment-item-section`. [不確定]
fn comment_token_of(root: &Value) -> Option<String> {
    all(root, "itemSectionRenderer")
        .into_iter()
        .filter(|s| s.get("sectionIdentifier").and_then(Value::as_str) == Some("comment-item-section"))
        .find_map(last_token)
}

/// The texts of the web layout. Every field is optional: a missing one is never an error.
/// Paths as in the anonymous web answer of 2026-12-26.
fn meta_of(root: &Value, description: &str) -> WatchMeta {
    let first = |key: &str| all(root, key).into_iter().next().unwrap_or(&Value::Null);
    let text_at = |v: &Value, path: &str| v.pointer(path).and_then(text).filter(|t| !t.is_empty());
    let primary = first("videoPrimaryInfoRenderer");
    let secondary = first("videoSecondaryInfoRenderer");
    let owner = secondary.pointer("/owner/videoOwnerRenderer").unwrap_or(&Value::Null);
    // `superTitleLink` can also be a place or a chart position: these have spaces or no `#`.
    let tags = primary
        .pointer("/superTitleLink/runs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|r| r.get("text")?.as_str())
        .filter(|t| t.len() > 1 && t.starts_with('#') && !t.contains(char::is_whitespace))
        .map(|t| Tag { text: t.to_string(), query: t.to_string() })
        .collect();
    // The transcript panel can have a menu of the same renderer: only the comment panel counts.
    let comments = all(root, "engagementPanelSectionListRenderer")
        .into_iter()
        .filter(|p| p.get("panelIdentifier").and_then(Value::as_str) == Some("engagement-panel-comments-section"))
        .find_map(|p| p.pointer("/header/engagementPanelTitleHeaderRenderer"))
        .unwrap_or(&Value::Null);
    let comment_sorts = comments
        .pointer("/menu/sortFilterSubMenuRenderer/subMenuItems")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|i| {
            Some(CommentSort {
                title: i.get("title")?.as_str()?.to_string(),
                token: i.pointer("/serviceEndpoint/continuationCommand/token")?.as_str()?.to_string(),
                selected: i.get("selected").and_then(Value::as_bool).unwrap_or(false),
            })
        })
        .collect();
    WatchMeta {
        views: text_at(primary, "/viewCount/videoViewCountRenderer/viewCount"),
        date: text_at(primary, "/dateText"),
        relative_date: text_at(primary, "/relativeDateText"),
        tags,
        description: text_parts(description),
        channel: text_at(owner, "/title"),
        channel_avatar: thumbnail(owner),
        channel_id: channel_at(owner, "/navigationEndpoint").or_else(|| channel_of_runs(owner.get("title")?)),
        subscribers: text_at(owner, "/subscriberCountText"),
        subscribed: secondary.pointer("/subscribeButton/subscribeButtonRenderer/subscribed").and_then(Value::as_bool).unwrap_or(false),
        comment_count: text_at(comments, "/contextualInfo"),
        comment_sorts,
    }
}

fn watch_of(body: &str, log: &Log) -> Res<WatchInfo> {
    let root: Value = serde_json::from_str(body).map_err(|_| protocol("response"))?;
    let description = description_of(&root).ok_or_else(|| protocol("description"))?;
    let chapters = chapters_of(&root)?;
    // The related list only: the comment token lives elsewhere in the same answer.
    let secondary = root.get("contents").and_then(|c| c.get("twoColumnWatchNextResults")).and_then(|t| t.get("secondaryResults"));
    let related = match secondary {
        Some(s) => cards_of(s, Kind::Next, false, log, grid_token(s))?,
        None => CardPage { cards: Vec::new(), next: None, history_off: false, logged_out: false, nudge: false, chips: Vec::new(), shorts: Vec::new() },
    };
    let meta = meta_of(&root, &description);
    Ok(WatchInfo { meta, description, chapters, related, comments: comment_token_of(&root), playlist: playlist_of(&root), members_only: all(&root, "videoPrimaryInfoRenderer").into_iter().any(members_only) })
}

/// The playlist panel of a `next` answer. None: no panel, or no `currentIndex` and `totalVideos`.
fn playlist_of(root: &Value) -> Option<PlaylistPos> {
    let p = root.get("contents")?.get("twoColumnWatchNextResults")?.get("playlist")?.get("playlist")?;
    let num = |k: &str| p.get(k).and_then(Value::as_u64).map(|n| n as usize);
    let (current_index, total) = (num("currentIndex")?, num("totalVideos")?);
    let items = p
        .get("contents")
        .and_then(Value::as_array)
        .map(|l| {
            l.iter()
                .filter_map(|c| c.get("playlistPanelVideoRenderer"))
                .filter_map(|r| {
                    let video_id = r.get("videoId").and_then(Value::as_str)?.to_string();
                    Some(PlaylistItem { video_id, title: r.get("title").and_then(text).unwrap_or_default(), channel: r.get("shortBylineText").and_then(text).unwrap_or_default(), members_only: members_only(r) })
                })
                .collect()
        })
        .unwrap_or_default();
    Some(PlaylistPos { current_index, total, infinite: p.get("isInfinite").and_then(Value::as_bool).unwrap_or(false), items })
}

/// One page of comments. Two shapes: `commentThreadRenderer.comment.commentRenderer`, and
/// `commentViewModel` with the `commentEntityPayload` in `frameworkUpdates`. [不確定]
fn comments_of(body: &str) -> Res<CommentPage> {
    let root: Value = serde_json::from_str(body).map_err(|_| protocol("response"))?;
    let mut entities = std::collections::HashMap::new();
    for m in all(&root, "mutations").into_iter().filter_map(Value::as_array).flatten() {
        if let Some(p) = m.get("payload").and_then(|p| p.get("commentEntityPayload")) {
            let key = p.get("key").and_then(Value::as_str).or_else(|| m.get("entityKey").and_then(Value::as_str)).unwrap_or("");
            entities.insert(key.to_string(), p);
        }
    }
    let mut comments = Vec::new();
    let mut next = None;
    let mut seen_items = false;
    for items in all(&root, "continuationItems").into_iter().filter_map(Value::as_array) {
        seen_items = true;
        for item in items {
            if let Some(t) = item.get("continuationItemRenderer") {
                next = last_token(t).or(next);
            } else if let Some(t) = item.get("commentThreadRenderer") {
                comments.push(thread_comment(t, &entities)?);
            }
        }
    }
    if !seen_items {
        return Err(protocol("continuationItems"));
    }
    Ok(CommentPage { comments, next })
}

fn thread_comment(t: &Value, entities: &std::collections::HashMap<String, &Value>) -> Res<Comment> {
    if let Some(c) = t.get("comment").and_then(|c| c.get("commentRenderer")) {
        let author = c.get("authorText").and_then(text).ok_or_else(|| protocol("comment.author"))?;
        let body = c.get("contentText").and_then(text).ok_or_else(|| protocol("comment.text"))?;
        let published = c.get("publishedTimeText").and_then(text).ok_or_else(|| protocol("comment.published"))?;
        let likes = c.get("voteCount").and_then(text).unwrap_or_default();
        return Ok(Comment {
            author,
            text: body,
            published,
            likes,
            avatar: c.get("authorThumbnail").and_then(|a| thumbnail(&json!({ "thumbnail": a }))),
            by_channel: c.get("authorIsChannelOwner").and_then(Value::as_bool).unwrap_or(false),
            pinned: c.pointer("/pinnedCommentBadge/pinnedCommentBadgeRenderer/label").and_then(text),
        });
    }
    let model = t.get("commentViewModel").map(|v| v.get("commentViewModel").unwrap_or(v));
    let key = model
        .and_then(|v| v.get("commentKey"))
        .and_then(Value::as_str)
        .ok_or_else(|| protocol("comment"))?;
    let e = entities.get(key).ok_or_else(|| protocol("commentEntityPayload"))?;
    let author = str_at(e, &["author", "displayName"]).ok_or_else(|| protocol("comment.author"))?.to_string();
    let body = str_at(e, &["properties", "content", "content"]).ok_or_else(|| protocol("comment.text"))?.to_string();
    let published = str_at(e, &["properties", "publishedTime"]).ok_or_else(|| protocol("comment.published"))?.to_string();
    let likes = str_at(e, &["toolbar", "likeCountNotliked"]).unwrap_or("").trim().to_string();
    Ok(Comment {
        author,
        text: body,
        published,
        likes,
        avatar: str_at(e, &["author", "avatarThumbnailUrl"]).filter(|u| !u.is_empty()).map(str::to_string),
        by_channel: e.pointer("/author/isCreator").and_then(Value::as_bool).unwrap_or(false),
        pinned: model.and_then(|v| v.get("pinnedText")?.as_str()).filter(|p| !p.is_empty()).map(str::to_string),
    })
}

/// The digits of `1,234 videos` as a number.
fn video_count(s: &str) -> Option<u64> {
    s.chars().filter(char::is_ascii_digit).collect::<String>().parse().ok()
}

/// A playlist of the old renderers.
fn playlist_info(r: &Value) -> Res<PlaylistInfo> {
    let id = r.get("playlistId").and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or_else(|| protocol("playlistId"))?;
    let title = r.get("title").and_then(text).ok_or_else(|| protocol("title"))?;
    let count = ["videoCountText", "videoCountShortText", "videoCount"]
        .iter()
        .find_map(|k| r.get(*k))
        .and_then(|v| v.as_str().map(str::to_string).or_else(|| text(v)))
        .and_then(|s| video_count(&s));
    let thumbnail = thumbnail(r).or_else(|| r.pointer("/thumbnails/0").and_then(|t| best_image(t.get("thumbnails")?)));
    Ok(PlaylistInfo { id: id.to_string(), title, count, thumbnail })
}

const LOCKUP_TAP: &str = "/rendererContext/commandContext/onTap/innertubeCommand";

fn lockup_playlist_id(r: &Value) -> Option<&str> {
    let tap = r.pointer(LOCKUP_TAP).and_then(|t| str_at(t, &["watchEndpoint", "playlistId"]));
    tap.filter(|s| !s.is_empty()).or_else(|| str_at(r, &["contentId"]).filter(|s| !s.is_empty()))
}

/// The kind of a lockup that is not listed: not a playlist (a course), a mix (`RD`) or a list of
/// Shorts (`YS`).
fn unlisted_lockup(r: &Value) -> Option<String> {
    match lockup_kind(r) {
        LockupKind::Video => return Some("LOCKUP_CONTENT_TYPE_VIDEO".to_string()),
        LockupKind::Other(k) if k != "LOCKUP_CONTENT_TYPE_PLAYLIST" => return Some(k),
        LockupKind::Other(_) => {}
    }
    let id = lockup_playlist_id(r).unwrap_or("");
    if id.starts_with("YS") || r.pointer(LOCKUP_TAP).is_some_and(|t| t.get("reelWatchEndpoint").is_some()) {
        Some("YS".to_string())
    } else {
        id.starts_with("RD").then(|| "RD".to_string())
    }
}

/// A playlist of a `lockupViewModel` (paths: `docs/qa/Y-PLAYLISTS-OBS2.md`).
fn playlist_of_lockup(r: &Value) -> Res<PlaylistInfo> {
    let id = lockup_playlist_id(r).ok_or_else(|| protocol("playlistId"))?;
    let title = r
        .pointer("/metadata/lockupMetadataViewModel/title/content")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| protocol("title"))?;
    let count = r
        .pointer("/contentImage/collectionThumbnailViewModel/primaryThumbnail/thumbnailViewModel/overlays")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|o| o.pointer("/thumbnailOverlayBadgeViewModel/thumbnailBadges")?.as_array())
        .flatten()
        .find_map(|b| video_count(str_at(b, &["thumbnailBadgeViewModel", "text"])?));
    let thumbnail = r.pointer("/contentImage/collectionThumbnailViewModel/primaryThumbnail/thumbnailViewModel/image/sources").and_then(best_image);
    Ok(PlaylistInfo { id: id.to_string(), title: title.to_string(), count, thumbnail })
}

/// The playlists of an answer. One without an id or a title is dropped and counted in the log.
/// When there are playlists and none can be read, the first failed field is the error
/// (REQ-YT-065).
fn playlists_of(body: &str, log: &Log) -> Res<PlaylistPage> {
    let root = parse(body)?;
    let next = grid_token(&root).map(|token| Continuation { kind: Kind::Browse, token });
    log_shape(&root, next.is_some(), log);
    let mut found = Vec::new();
    collect(&root, &["gridPlaylistRenderer", "playlistRenderer", "lockupViewModel"], &mut found);
    if found.is_empty() && unread_items(&root) > 0 {
        // Items, and no renderer that is known: the format changed (the log has the names).
        return Err(protocol("renderer"));
    }
    let mut lists = Vec::new();
    let mut skipped: std::collections::BTreeMap<String, u32> = std::collections::BTreeMap::new();
    let mut dropped = 0u32;
    let mut first_error: Option<Error> = None;
    for (name, r) in found {
        let info = if name == "lockupViewModel" {
            if let Some(kind) = unlisted_lockup(r) {
                *skipped.entry(kind).or_default() += 1;
                continue;
            }
            playlist_of_lockup(r)
        } else {
            playlist_info(r)
        };
        match info {
            Ok(p) => lists.push(p),
            Err(e) => {
                dropped += 1;
                first_error.get_or_insert(e);
            }
        }
    }
    if !skipped.is_empty() {
        let kinds: Vec<String> = skipped.iter().map(|(k, n)| format!("{k}:{n}")).collect();
        log(&format!("[youtube] playlists skipped kinds=[{}]", kinds.join(",")));
    }
    if dropped > 0 {
        log(&format!("[youtube] playlists dropped n={dropped}"));
    }
    match first_error {
        Some(e) if lists.is_empty() => Err(e),
        _ => Ok(PlaylistPage { lists, next }),
    }
}

impl ChannelTabKind {
    /// The last part of the address of the tab. The shown name is in the language of the request.
    pub fn path(self) -> &'static str {
        match self {
            ChannelTabKind::Videos => "videos",
            ChannelTabKind::Playlists => "playlists",
        }
    }
}

/// The top and the tabs of a channel answer (paths: `docs/qa/Y-CHANNEL-OBS.md`).
fn channel_of(root: &Value) -> Res<ChannelInfo> {
    let tabs = root.pointer("/contents/twoColumnBrowseResultsRenderer/tabs").and_then(Value::as_array).ok_or_else(|| protocol("tabs"))?;
    let tabs = tabs
        .iter()
        .filter_map(|t| {
            let t = t.get("tabRenderer")?;
            let url = t.pointer("/endpoint/commandMetadata/webCommandMetadata/url")?.as_str()?;
            let last = url.split(['?', '#']).next()?.trim_end_matches('/').rsplit('/').next()?;
            let kind = [ChannelTabKind::Videos, ChannelTabKind::Playlists].into_iter().find(|k| k.path() == last)?;
            let of = |k: &str| str_at(t, &["endpoint", "browseEndpoint", k]).filter(|s| !s.is_empty()).map(str::to_string);
            Some(ChannelTab { kind, title: str_at(t, &["title"])?.to_string(), browse_id: of("browseId")?, params: of("params")? })
        })
        .collect();
    let head = root.pointer("/header/pageHeaderRenderer/content/pageHeaderViewModel").unwrap_or(&Value::Null);
    let some = |v: Option<&Value>| v.and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let parts = head
        .pointer("/metadata/contentMetadataViewModel/metadataRows")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|r| r.get("metadataParts")?.as_array())
        .flatten()
        .filter_map(|p| some(p.pointer("/text/content")));
    let (handles, facts): (Vec<String>, Vec<String>) = parts.partition(|p| p.starts_with('@'));
    Ok(ChannelInfo {
        name: some(head.pointer("/title/dynamicTextViewModel/text/content")).or_else(|| some(root.pointer("/metadata/channelMetadataRenderer/title"))),
        avatar: head.pointer("/image/decoratedAvatarViewModel/avatar/avatarViewModel/image/sources").and_then(best_image),
        handle: handles.into_iter().next(),
        facts,
        subscribed: subscribed(root, head),
        tabs,
    })
}

/// The account has subscribed: the state that the `subscribeButtonViewModel` of the header names,
/// in `frameworkUpdates`. The texts and the states inside the button are there for both cases, so
/// they say nothing. [不確定] No logged-in answer was seen (qa records it); no such state: false.
fn subscribed(root: &Value, head: &Value) -> bool {
    let buttons = head.get("actions").map(|a| all(a, "subscribeButtonViewModel")).unwrap_or_default();
    let Some(key) = buttons.iter().find_map(|b| str_at(b, &["stateEntityStoreKey"])) else { return false };
    let updates = root.get("frameworkUpdates").map(|u| all(u, "subscriptionStateEntity")).unwrap_or_default();
    updates.iter().any(|e| str_at(e, &["key"]) == Some(key) && e.get("subscribed").and_then(Value::as_bool) == Some(true))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::io::{Read, Write};
    #[cfg(unix)]
    use std::net::TcpListener;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;

    const COOKIE: &str = "SAPISID=fakesecretvalue; SID=other";
    #[cfg(unix)]
    const UA: &str = "Fake/1.0 (test agent)";

    #[cfg(unix)]
    #[derive(Clone, Debug)]
    struct Seen {
        path: String,
        ua: String,
        body: Value,
        /// The `Cookie` and `Authorization` headers are in the request.
        cookie: bool,
        auth: bool,
        /// The `X-Goog-Visitor-Id` header is in the request.
        visitor_id: bool,
    }

    /// A fake HTTP server: records each request, answers with `replies` in turn (the last one
    /// repeats).
    #[cfg(unix)]
    fn server(replies: Vec<String>) -> (String, Arc<Mutex<Vec<Seen>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let seen: Arc<Mutex<Vec<Seen>>> = Arc::default();
        let log = seen.clone();
        std::thread::spawn(move || {
            for (i, conn) in listener.incoming().enumerate() {
                let Ok(mut s) = conn else { return };
                let mut buf = Vec::new();
                let mut chunk = [0u8; 4096];
                let (head_end, len) = loop {
                    let n = s.read(&mut chunk).unwrap_or(0);
                    buf.extend_from_slice(&chunk[..n]);
                    if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&buf[..p]).to_lowercase();
                        let len = head
                            .lines()
                            .find_map(|l| l.strip_prefix("content-length:").and_then(|v| v.trim().parse::<usize>().ok()))
                            .unwrap_or(0);
                        break (p + 4, len);
                    }
                    if n == 0 {
                        return;
                    }
                };
                while buf.len() < head_end + len {
                    let n = s.read(&mut chunk).unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    buf.extend_from_slice(&chunk[..n]);
                }
                let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
                let path = head.lines().next().unwrap_or("").split_whitespace().nth(1).unwrap_or("").split('?').next().unwrap_or("").to_string();
                let ua = head
                    .lines()
                    .find_map(|l| l.to_lowercase().starts_with("user-agent:").then(|| l[11..].trim().to_string()))
                    .unwrap_or_default();
                let body = serde_json::from_slice(&buf[head_end..]).unwrap_or(Value::Null);
                let lower = head.to_lowercase();
                let has = |n: &str| lower.lines().any(|l| l.starts_with(n));
                log.lock().unwrap().push(Seen { path, ua, body, cookie: has("cookie:"), auth: has("authorization:"), visitor_id: has("x-goog-visitor-id:") });
                let reply = replies.get(i).or(replies.last()).cloned().unwrap_or_default();
                // `status:<code>` as a reply: an empty answer with that status.
                let (code, reply) = match reply.strip_prefix("status:").and_then(|c| c.parse::<u16>().ok()) {
                    Some(c) => (c, String::new()),
                    None => (200, reply),
                };
                let _ = write!(s, "HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", reply.len(), reply);
            }
        });
        (base, seen)
    }

    #[cfg(unix)]
    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("nf-ytcat-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Writing a fake helper and starting it must not overlap with another test's fork
    /// (ETXTBSY): each test that starts a fake helper holds this lock for its whole run.
    #[cfg(unix)]
    static HELPER_LOCK: Mutex<()> = Mutex::new(());

    #[cfg(unix)]
    fn serial() -> std::sync::MutexGuard<'static, ()> {
        HELPER_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[cfg(unix)]
    const CV: &str = "9.9.test";

    /// A fake helper: prints the `--client-info` line and counts its runs in `runs`.
    #[cfg(unix)]
    fn helper(dir: &std::path::Path, code: i32) -> PathBuf {
        helper_line(dir, code, &format!(r#"{{"user_agent":"{UA}","client_version":"{CV}"}}"#))
    }

    #[cfg(unix)]
    fn helper_line(dir: &std::path::Path, code: i32, line: &str) -> PathBuf {
        let p = dir.join("fake-helper");
        let script = format!("#!/bin/sh\n[ \"$1\" = --noop ] && exit 0\necho x >> '{}'\n[ \"$1\" = --client-info ] || exit 9\necho '{line}'\nexit {code}\n", dir.join("runs").display());
        std::fs::write(&p, script).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        // Another thread may fork while the file is open for writing; that child keeps the
        // write fd until its exec, and exec of this file fails with ETXTBSY meanwhile.
        // Probe with `--noop` (exits before logging a run) until the file can be executed.
        for _ in 0..200 {
            match std::process::Command::new(&p).arg("--noop").status() {
                Err(e) if e.raw_os_error() == Some(26) => std::thread::sleep(std::time::Duration::from_millis(10)),
                r => {
                    r.unwrap();
                    break;
                }
            }
        }
        p
    }

    #[cfg(unix)]
    fn runs(dir: &std::path::Path) -> usize {
        std::fs::read_to_string(dir.join("runs")).map(|s| s.lines().count()).unwrap_or(0)
    }

    #[cfg(unix)]
    fn catalog(base: &str, dir: &std::path::Path) -> (Catalog, Arc<Mutex<Vec<String>>>) {
        let lines: Arc<Mutex<Vec<String>>> = Arc::default();
        let l = lines.clone();
        let cfg = Config { base_url: base.to_string(), helper: helper(dir, 0), cookie: Some(COOKIE.into()) };
        (Catalog::with_log(cfg, Arc::new(move |s: &str| l.lock().unwrap().push(s.to_string()))), lines)
    }

    fn thumbs(widths: &[u64]) -> Value {
        json!({ "thumbnails": widths.iter().map(|w| json!({"url": format!("https://img.test/{w}.jpg"), "width": w, "height": w / 2})).collect::<Vec<_>>() })
    }

    fn video(id: &str) -> Value {
        json!({
            "videoId": id,
            "title": { "runs": [{ "text": format!("title {id}") }] },
            "ownerText": { "runs": [{ "text": "channel A" }] },
            "lengthText": { "simpleText": "1:02:03" },
            "thumbnail": thumbs(&[320, 720, 1280]),
            "viewCountText": { "simpleText": "12 views" },
            "publishedTimeText": { "simpleText": "1 day ago" },
        })
    }

    #[cfg(unix)]
    fn token(t: &str) -> Value {
        json!({ "continuationItemRenderer": { "continuationEndpoint": { "continuationCommand": { "token": t } } } })
    }

    #[cfg(unix)]
    fn grid(items: Vec<Value>) -> String {
        let contents: Vec<Value> = items.into_iter().map(|v| if v.get("continuationItemRenderer").is_some() { v } else { json!({"richItemRenderer": {"content": {"videoRenderer": v}}}) }).collect();
        json!({"contents": {"twoColumnBrowseResultsRenderer": {"tabs": [{"tabRenderer": {"content": {"richGridRenderer": {"contents": contents}}}}]}}}).to_string()
    }

    #[cfg(unix)]
    fn ids(p: &CardPage) -> Vec<&str> {
        p.cards.iter().map(|c| c.video_id.as_str()).collect()
    }

    #[test]
    fn service_name_and_no_profiles() {
        assert_eq!(crate::service::ServiceId::YouTube.name(), "youtube");
        assert_eq!(profiles().err(), Some(ProfileError::Unsupported));
        assert_eq!(switch_profile("x", None).err(), Some(ProfileError::Unsupported));
    }

    #[cfg(unix)]
    #[test]
    fn home_cards_five_fields_in_order() {
        let _g = serial();
        let dir = tmp("home");
        let (base, seen) = server(vec![grid(vec![video("aaa"), video("bbb"), video("ccc")])]);
        let (c, _) = catalog(&base, &dir);
        let page = c.home().unwrap();
        assert_eq!(ids(&page), ["aaa", "bbb", "ccc"]);
        assert_eq!(
            page.cards[0],
            Card { video_id: "aaa".into(), title: "title aaa".into(), channel: "channel A".into(), channel_id: None, length_secs: 3723, thumbnail: "https://img.test/720.jpg".into(), views: "12 views".into(), published: "1 day ago".into(), resume_secs: None, progress_pct: None, avatar: None, members_only: false }
        );
        let s = seen.lock().unwrap();
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].path, "/youtubei/v1/browse");
        assert_eq!(s[0].body["browseId"], "FEwhat_to_watch");
    }

    #[cfg(unix)]
    #[test]
    fn subscriptions_browse_id() {
        let _g = serial();
        let dir = tmp("subs");
        let (base, seen) = server(vec![grid(vec![video("s1"), video("s2")])]);
        let (c, _) = catalog(&base, &dir);
        assert_eq!(ids(&c.subscriptions().unwrap()), ["s1", "s2"]);
        assert_eq!(seen.lock().unwrap()[0].body["browseId"], "FEsubscriptions");
    }

    #[test]
    fn thumbnail_rule() {
        let mut v = video("t");
        v["thumbnail"] = thumbs(&[1280, 1920]);
        assert_eq!(thumbnail(&v).unwrap(), "https://img.test/1280.jpg");
        v["thumbnail"] = thumbs(&[320, 720, 1280]);
        assert_eq!(thumbnail(&v).unwrap(), "https://img.test/720.jpg");
    }

    /// A Shorts card of the home; `n` names it.
    fn lockup_short(n: usize, badge: bool) -> Value {
        let source = |w: u64, h: u64| json!({"url": format!("https://img.test/{n}-{w}x{h}.jpg"), "width": w, "height": h});
        let mut v = json!({
            "onTap": {"innertubeCommand": {"reelWatchEndpoint": {"videoId": format!("s{n}"), "params": "not-used"}}},
            "overlayMetadata": {"primaryText": {"content": format!("title {n}")}, "secondRow": {"metadataParts": [{"text": {"content": format!("{n}K views")}}]}},
            "thumbnailViewModel": {"thumbnailViewModel": {"image": {"sources": [source(405, 720), source(405, 608)]}}},
        });
        if badge {
            v["badge"] = json!({"badgeViewModel": {"badgeText": "New", "badgeStyle": "BADGE_OVERLAY_WHITE"}});
        }
        v
    }

    fn shelf_of(row: usize, cards: Vec<Value>) -> Value {
        let items: Vec<Value> = cards.into_iter().map(|c| json!({"richItemRenderer": {"content": {"shortsLockupViewModel": c}}})).collect();
        json!({"richSectionRenderer": {"content": {"richShelfRenderer": {"title": {"runs": [{"text": "Shorts"}]}, "rowIndex": row, "contents": items}}}})
    }

    /// REQ-YT-200: the shelves of the home, the 5 fields of a card, and what is left out.
    #[test]
    fn shorts_shelves_of_the_home() {
        let nine = |from: usize| (from..from + 9).map(|n| lockup_short(n, n % 2 == 0)).collect::<Vec<_>>();
        let body = |shelves: Vec<Value>| json!({"contents": {"richGridRenderer": {"contents": shelves}}}).to_string();
        let read = |body: &str, kind: Kind| {
            let lines = Arc::new(Mutex::new(Vec::new()));
            let out = lines.clone();
            let log: Log = Arc::new(move |l: &str| out.lock().unwrap().push(l.to_string()));
            (cards_page(body, kind, false, &log).unwrap(), lines.lock().unwrap().join("\n"))
        };

        let home = body(vec![shelf_of(1, nine(0)), shelf_of(3, nine(10))]);
        let (page, log) = read(&home, Kind::Home);
        assert_eq!(page.shorts.iter().map(|s| (s.row_index, s.title.as_str(), s.cards.len())).collect::<Vec<_>>(), [(Some(1), "Shorts", 9), (Some(3), "Shorts", 9)]);
        let ids: Vec<&str> = page.shorts[0].cards.iter().map(|c| c.card.video_id.as_str()).collect();
        assert_eq!(ids, ["s0", "s1", "s2", "s3", "s4", "s5", "s6", "s7", "s8"]);
        let c = &page.shorts[0].cards[0];
        assert_eq!((c.card.title.as_str(), c.card.views.as_str(), c.card.thumbnail.as_str(), c.badge.as_str()), ("title 0", "0K views", "https://img.test/0-405x608.jpg", "New"));
        assert_eq!(page.shorts[0].cards[1].badge, "");
        assert!(page.cards.is_empty());
        assert_eq!(log.matches("[youtube] shorts shelf row=").count(), 2);
        assert!(log.contains("[youtube] shorts shelf row=0 before=0 row_index=3 cards=9"), "{log}");
        assert!(!log.contains("catalog skipped"), "{log}");

        // Only a 9:16 picture; no video id; an ad; a shelf with no card left.
        let mut tall = lockup_short(1, false);
        tall["thumbnailViewModel"]["thumbnailViewModel"]["image"]["sources"] = json!([{"url": "https://img.test/tall.jpg", "width": 405, "height": 720}]);
        let mut no_id = lockup_short(2, false);
        no_id["onTap"] = json!({});
        let mut shelf = shelf_of(0, vec![tall, no_id.clone()]);
        shelf["richSectionRenderer"]["content"]["richShelfRenderer"]["contents"].as_array_mut().unwrap().push(json!({"richItemRenderer": {"content": {"adSlotRenderer": {}}}}));
        let (page, log) = read(&body(vec![shelf, shelf_of(1, vec![no_id; 9])]), Kind::Home);
        assert_eq!(page.shorts.len(), 1);
        assert_eq!(page.shorts[0].cards.iter().map(|c| c.card.thumbnail.as_str()).collect::<Vec<_>>(), ["https://img.test/tall.jpg"]);
        assert!(!log.contains("catalog skipped"), "{log}");

        // Not the home: the Shorts are left out and counted, as before (REQ-YT-041).
        let (page, log) = read(&home, Kind::Browse);
        assert!(page.shorts.is_empty() && page.cards.is_empty());
        assert!(log.contains("[youtube] catalog skipped live=0 shorts=18 members=0"), "{log}");
    }

    /// REQ-YT-201 (b): a shelf is placed by the videos before it in `contents[]`, not by `rowIndex`.
    #[test]
    fn shorts_shelves_by_their_place() {
        let read = |contents: Vec<Value>| {
            let lines = Arc::new(Mutex::new(Vec::new()));
            let out = lines.clone();
            let log: Log = Arc::new(move |l: &str| out.lock().unwrap().push(l.to_string()));
            let body = json!({"contents": {"richGridRenderer": {"contents": contents}}}).to_string();
            (cards_page(&body, Kind::Home, false, &log).unwrap(), lines.lock().unwrap().join("\n"))
        };
        let item = |r: Value| json!({"richItemRenderer": {"content": r}});
        let videos = |r: std::ops::Range<usize>| r.map(|n| item(json!({"videoRenderer": video(&format!("v{n}"))}))).collect::<Vec<_>>();
        let shelf = |row_index: Option<usize>, cards: Vec<Value>| {
            let mut s = shelf_of(0, cards);
            let r = s["richSectionRenderer"]["content"]["richShelfRenderer"].as_object_mut().unwrap();
            r.remove("rowIndex");
            r.extend(row_index.map(|n| ("rowIndex".to_string(), json!(n))));
            s
        };
        let in_order = |page: &CardPage, n: usize| assert_eq!(page.cards.iter().map(|c| c.video_id.clone()).collect::<Vec<_>>(), (0..n).map(|i| format!("v{i}")).collect::<Vec<_>>());

        // 4 videos, a shelf, 6 videos with an ad and a video that is dropped between them, a
        // shelf, 2 videos. A shelf without a card changes nothing.
        let mut bad = video("bad");
        bad.as_object_mut().unwrap().remove("title");
        let mut no_id = lockup_short(30, false);
        no_id["onTap"] = json!({});
        let contents = [
            videos(0..4),
            vec![shelf(None, vec![lockup_short(1, false), lockup_short(2, false)])],
            videos(4..7),
            vec![item(json!({"adSlotRenderer": {"videoRenderer": video("ad")}})), item(json!({"videoRenderer": bad})), shelf(None, vec![no_id])],
            videos(7..10),
            vec![shelf(None, vec![lockup_short(11, false)])],
            videos(10..12),
        ]
        .concat();
        let (page, log) = read(contents);
        assert_eq!(page.shorts.iter().map(|s| (s.before, s.row_index, s.cards.len())).collect::<Vec<_>>(), [(4, None, 2), (10, None, 1)]);
        in_order(&page, 12);
        let shelves: Vec<&str> = log.lines().filter(|l| l.contains("shorts shelf")).collect();
        assert_eq!(shelves, ["[youtube] shorts shelf row=2 before=4 row_index=none cards=2", "[youtube] shorts shelf row=5 before=10 row_index=none cards=1"]);

        // An odd number of videos; the `rowIndex` of the answer changes only the log.
        for (index, name) in [(None, "none"), (Some(1), "1")] {
            let (page, log) = read([videos(0..3), vec![shelf(index, vec![lockup_short(1, false)])], videos(3..6)].concat());
            assert_eq!(page.shorts[0].before, 3);
            in_order(&page, 6);
            assert!(log.contains(&format!("[youtube] shorts shelf row=2 before=3 row_index={name} cards=1")), "{log}");
        }
    }

    /// REQ-YT-202 (a): 5 cards a page; the last page has the rest.
    #[test]
    fn shorts_pages_of_five() {
        assert_eq!([0, 1, 5, 6, 9, 10].map(shorts_pages), [0, 1, 1, 2, 2, 2]);
        assert_eq!(shorts_range(9, 0), 0..5);
        assert_eq!(shorts_range(9, 1), 5..9);
        assert_eq!(shorts_range(9, 2), 9..9);
        assert_eq!(shorts_range(3, 0), 0..3);
    }

    #[cfg(unix)]
    #[test]
    fn skips_live_shorts_members_and_logs() {
        let _g = serial();
        let dir = tmp("skip");
        let mut live = video("live1");
        live["thumbnailOverlays"] = json!([{"thumbnailOverlayTimeStatusRenderer": {"style": "LIVE"}}]);
        let mut short = video("short1");
        short["navigationEndpoint"] = json!({"commandMetadata": {"webCommandMetadata": {"url": "/shorts/short1"}}});
        let mut member = video("mem1");
        member["badges"] = json!([{"metadataBadgeRenderer": {"style": "BADGE_STYLE_TYPE_MEMBERS_ONLY"}}]);
        let (base, _) = server(vec![grid(vec![video("ok1"), live, short, member, video("ok2")])]);
        let (c, lines) = catalog(&base, &dir);
        let page = c.home().unwrap();
        assert_eq!(ids(&page), ["ok1", "mem1", "ok2"]);
        assert_eq!(page.cards.iter().map(|c| c.members_only).collect::<Vec<_>>(), [false, true, false]);
        assert!(lines.lock().unwrap().iter().any(|l| l == "[youtube] catalog skipped live=1 shorts=1 members=1"));
    }

    /// REQ-YT-190: the badge style counts in both formats, the badge text does not.
    #[test]
    fn members_only_by_the_badge_style() {
        let lockup = |badge: Value| json!({"metadata": {"lockupMetadataViewModel": {"metadata": {"contentMetadataViewModel": {"metadataRows": [
            {"metadataParts": [{"text": {"content": "channel"}}]}, {"badges": [{"badgeViewModel": badge}]}]}}}}});
        assert!(members_only(&lockup(json!({"badgeStyle": "BADGE_MEMBERS_ONLY", "badgeText": "會員專屬"}))));
        assert!(!members_only(&lockup(json!({"badgeStyle": "BADGE_NEW", "badgeText": "Members only"}))));
        let old = |style: &str| json!({"badges": [{"metadataBadgeRenderer": {"style": style, "label": "Members only"}}]});
        assert!(members_only(&old("BADGE_STYLE_TYPE_MEMBERS_ONLY")));
        assert!(!members_only(&old("BADGE_STYLE_TYPE_SIMPLE")));
        assert!(!members_only(&video("plain")));
        // The watch page: the title badge.
        let watch = |primary: Value| {
            let body = json!({"contents": {"twoColumnWatchNextResults": {"results": {"results": {"contents": [
                {"videoPrimaryInfoRenderer": primary}, {"videoSecondaryInfoRenderer": {}}]}}}}});
            let log: Log = Arc::new(|_: &str| {});
            watch_of(&body.to_string(), &log).unwrap().members_only
        };
        assert!(watch(old("BADGE_STYLE_TYPE_MEMBERS_ONLY")));
        assert!(!watch(json!({})));
    }

    /// REQ-YT-041, 192: a lockup for members stays in the answer with its mark, and is counted.
    #[cfg(unix)]
    #[test]
    fn members_lockups_are_kept_and_counted() {
        let mut m = lockup("m1", "LOCKUP_CONTENT_TYPE_VIDEO", "13:17");
        let rows = "/richItemRenderer/content/lockupViewModel/metadata/lockupMetadataViewModel/metadata/contentMetadataViewModel/metadataRows";
        m.pointer_mut(rows).unwrap().as_array_mut().unwrap().push(json!({"badges": [{"badgeViewModel": {"badgeStyle": "BADGE_MEMBERS_ONLY", "badgeText": "Members only"}}]}));
        let body: Value = serde_json::from_str(&lockup_grid(vec![lockup("a", "LOCKUP_CONTENT_TYPE_VIDEO", "13:17"), m, lockup("b", "LOCKUP_CONTENT_TYPE_VIDEO", "13:17")])).unwrap();
        let (p, log) = shape(&body, Kind::Browse, false);
        assert_eq!(p.cards.iter().map(|c| (c.video_id.as_str(), c.members_only)).collect::<Vec<_>>(), [("a", false), ("m1", true), ("b", false)]);
        assert!(log.contains("[youtube] catalog skipped live=0 shorts=0 members=1"), "{log}");
    }

    /// REQ-YT-190 (c): the cards of a shelf that links to the members only list of the channel are
    /// for members. The commerce badge says nothing.
    #[cfg(unix)]
    #[test]
    fn members_only_by_the_shelf_link() {
        let card = |id: String| {
            let mut v = channel_card(&id, &[&["37 views", "1mo ago"]])["richItemRenderer"]["content"].take();
            let rows = "/lockupViewModel/metadata/lockupMetadataViewModel/metadata/contentMetadataViewModel/metadataRows";
            v.pointer_mut(rows).unwrap().as_array_mut().unwrap().push(json!({"badges": [{"badgeViewModel": {"badgeStyle": "BADGE_COMMERCE", "badgeText": "Members only"}}]}));
            v
        };
        let shelf = |id: &str, name: &str| {
            let items: Vec<Value> = (0..12).map(|n| card(format!("{name}{n}"))).collect();
            json!({"itemSectionRenderer": {"contents": [{"shelfRenderer": {
                "endpoint": {"browseEndpoint": {"browseId": id}}, "content": {"horizontalListRenderer": {"items": items}}}}]}})
        };
        let read = |shelves: Vec<Value>| shape(&channel_page(&ALL_TABS, json!({"sectionListRenderer": {"contents": shelves}})), Kind::Channel, false);
        for (id, members) in [("VLUUMOfake", true), ("UCfake", false), ("VLPLfake", false)] {
            let (p, log) = read(vec![shelf(id, "v")]);
            assert_eq!(p.cards.iter().map(|c| c.members_only).collect::<Vec<_>>(), [members; 12], "{id}");
            assert_eq!(log.contains("members=12"), members, "{log}");
        }
        // Only the cards of that shelf.
        let (p, log) = read(vec![shelf("VLPLfake", "a"), shelf("VLUUMOfake", "m"), shelf("UCfake", "b")]);
        assert_eq!(p.cards.len(), 36);
        assert!(p.cards.iter().all(|c| c.members_only == c.video_id.starts_with('m')));
        assert!(log.contains("members=12"), "{log}");
    }

    /// REQ-YT-190 (c): all the pages of a `UUMO` playlist are for members, without another request.
    #[cfg(unix)]
    #[test]
    fn members_only_by_the_playlist_id() {
        let _g = serial();
        let dir = tmp("members-list");
        let first = json!({"contents": {"playlistVideoListRenderer": {"contents": [{"playlistVideoRenderer": video("p1")}, token("T2")]}}}).to_string();
        let more = json!({"onResponseReceivedActions": [{"appendContinuationItemsAction": {"continuationItems": [{"playlistVideoRenderer": video("p2")}]}}]}).to_string();
        let (base, seen) = server([&first, &more].repeat(3).into_iter().cloned().collect());
        let (c, _) = catalog(&base, &dir);
        let marks = |p: &CardPage| p.cards.iter().map(|c| (c.video_id.clone(), c.members_only)).collect::<Vec<_>>();
        for (id, public, members) in [("UUMOfake", false, true), ("UUMOfake", true, true), ("PLfake", false, false)] {
            let page = if public { c.channel_playlist(id) } else { c.playlist(id) }.unwrap();
            assert_eq!(marks(&page), [("p1".to_string(), members)]);
            assert_eq!(marks(&c.next_page(&page).unwrap().unwrap()), [("p2".to_string(), members)]);
        }
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 6);
        assert!(seen.iter().all(|s| s.path == "/youtubei/v1/browse"));
        assert_eq!((seen[0].body["browseId"].as_str(), seen[1].body["continuation"].as_str()), (Some("VLUUMOfake"), Some("T2")));
    }

    #[cfg(unix)]
    #[test]
    fn search_takes_videos_only() {
        let _g = serial();
        let dir = tmp("search");
        let body = json!({"contents": {"twoColumnSearchResultsRenderer": {"primaryContents": {"sectionListRenderer": {"contents": [{"itemSectionRenderer": {"contents": [
            {"videoRenderer": video("v1")},
            {"channelRenderer": {"channelId": "UC1", "title": {"simpleText": "a channel"}}},
            {"videoRenderer": video("v2")},
            {"playlistRenderer": {"playlistId": "PL1", "title": {"simpleText": "a list"}, "videoCount": "4"}},
            {"videoRenderer": video("v3")},
        ]}}]}}}}}).to_string();
        let (base, seen) = server(vec![body]);
        let (c, _) = catalog(&base, &dir);
        assert_eq!(ids(&c.search("hello world").unwrap()), ["v1", "v2", "v3"]);
        let s = seen.lock().unwrap();
        assert_eq!(s[0].path, "/youtubei/v1/search");
        assert_eq!(s[0].body["query"], "hello world");
        let keys: Vec<&String> = s[0].body.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["context", "query"], "no sort or filter parameter");
    }

    #[cfg(unix)]
    #[test]
    fn playlists_and_one_playlist() {
        let _g = serial();
        let dir = tmp("pl");
        let list = json!({"contents": [{"gridPlaylistRenderer": {"playlistId": "PLtest", "title": {"runs": [{"text": "mine"}]}, "videoCountText": {"runs": [{"text": "1,234"}, {"text": " videos"}]}}}]}).to_string();
        let items = json!({"contents": {"playlistVideoListRenderer": {"contents": [
            {"playlistVideoRenderer": {"videoId": "p1", "title": {"runs": [{"text": "one"}]}, "shortBylineText": {"runs": [{"text": "ch"}]}, "lengthText": {"simpleText": "0:30"}, "thumbnail": thumbs(&[168])}},
            {"playlistVideoRenderer": {"videoId": "p2", "title": {"runs": [{"text": "two"}]}, "shortBylineText": {"runs": [{"text": "ch"}]}, "lengthText": {"simpleText": "5:00"}, "thumbnail": thumbs(&[168])}},
        ]}}}).to_string();
        let (base, seen) = server(vec![list, items]);
        let (c, _) = catalog(&base, &dir);
        assert_eq!(c.playlists().unwrap(), vec![PlaylistInfo { id: "PLtest".into(), title: "mine".into(), count: Some(1234), thumbnail: None }]);
        assert_eq!(ids(&c.playlist("PLtest").unwrap()), ["p1", "p2"]);
        let s = seen.lock().unwrap();
        assert_eq!(s[1].path, "/youtubei/v1/browse");
        assert_eq!(s[1].body["browseId"], "VLPLtest");
    }

    /// A playlist lockup of the web page. `tap` is the endpoint of the tap command.
    fn list_lockup(id: &str, kind: &str, tap: &str, badge: &str) -> Value {
        json!({"richItemRenderer": {"content": {"lockupViewModel": {
            "contentId": id,
            "contentType": kind,
            "contentImage": {"collectionThumbnailViewModel": {"primaryThumbnail": {"thumbnailViewModel": {"overlays": [
                {"thumbnailOverlayBadgeViewModel": {"thumbnailBadges": [{"thumbnailBadgeViewModel": {"text": badge}}]}}
            ]}}}},
            "metadata": {"lockupMetadataViewModel": {"title": {"content": format!("title {id}")}}},
            "rendererContext": {"commandContext": {"onTap": {"innertubeCommand": {tap: {"playlistId": id}}}}}
        }}}})
    }

    fn read_lists(items: Vec<Value>) -> (Res<Vec<PlaylistInfo>>, String) {
        let lines: Arc<Mutex<Vec<String>>> = Arc::default();
        let l = lines.clone();
        let log: Log = Arc::new(move |s: &str| l.lock().unwrap().push(s.to_string()));
        let r = playlists_of(&json!({"contents": {"richGridRenderer": {"contents": items}}}).to_string(), &log);
        let text = lines.lock().unwrap().join("\n");
        (r.map(|p| p.lists), text)
    }

    const LIST: &str = "LOCKUP_CONTENT_TYPE_PLAYLIST";

    /// REQ-YT-045: the playlists of the web page format. A mix, a list of Shorts and a course are
    /// not listed.
    #[test]
    fn playlists_of_lockups() {
        let (r, log) = read_lists(vec![
            list_lockup("WL", LIST, "watchEndpoint", "1,234 videos"),
            list_lockup("PLa", LIST, "watchEndpoint", "1 video"),
            list_lockup("FLa", LIST, "watchEndpoint", "7 videos"),
            list_lockup("RDa", LIST, "watchEndpoint", "Mix"),
            list_lockup("YS", LIST, "reelWatchEndpoint", "3 videos"),
            list_lockup("PLc", "LOCKUP_CONTENT_TYPE_COURSE", "watchEndpoint", "9 lessons"),
        ]);
        let info = |id: &str, n: u64| PlaylistInfo { id: id.into(), title: format!("title {id}"), count: Some(n), thumbnail: None };
        assert_eq!(r.unwrap(), [info("WL", 1234), info("PLa", 1), info("FLa", 7)]);
        assert!(log.contains("reply renderers=["), "{log}");
        assert!(log.contains("skipped kinds=[LOCKUP_CONTENT_TYPE_COURSE:1,RD:1,YS:1]"), "{log}");
        assert!(!log.contains("title") && !log.contains("PLa") && !log.contains("dropped"), "{log}");
    }

    /// No number of videos is `None`; the id of the tap command goes before `contentId`; an item
    /// without an id or a title is dropped.
    #[test]
    fn playlist_lockup_with_missing_fields() {
        const L: &str = "/richItemRenderer/content/lockupViewModel";
        let with = |f: &dyn Fn(&mut Value)| {
            let mut v = list_lockup("PLa", LIST, "watchEndpoint", "5 videos");
            f(v.pointer_mut(L).unwrap());
            v
        };
        let no_count = with(&|l| l["contentImage"] = json!({}));
        let tap_id = with(&|l| l["contentId"] = json!("PLother"));
        let content_id = with(&|l| l["rendererContext"] = json!({}));
        let no_title = with(&|l| l["metadata"] = json!({}));
        let no_id = with(&|l| {
            l["contentId"] = json!("");
            l["rendererContext"] = json!({});
        });
        let (r, log) = read_lists(vec![no_count, tap_id, content_id, no_title.clone(), no_id.clone()]);
        let got: Vec<(String, Option<u64>)> = r.unwrap().into_iter().map(|p| (p.id, p.count)).collect();
        assert_eq!(got, [("PLa".into(), None), ("PLa".into(), Some(5)), ("PLa".into(), Some(5))]);
        assert!(log.contains("playlists dropped n=2"), "{log}");
        assert_eq!(read_lists(vec![no_title, no_id]).0.unwrap_err(), protocol("title"));
    }

    #[test]
    fn playlists_of_an_unknown_renderer_is_a_format_change() {
        let (r, log) = read_lists(vec![json!({"richItemRenderer": {"content": {"futureRenderer": {}}}})]);
        assert_eq!(r.unwrap_err(), protocol("renderer"));
        assert!(log.contains("futureRenderer:1"), "{log}");
        assert_eq!(read_lists(Vec::new()).0.unwrap(), []);
    }

    #[cfg(unix)]
    #[test]
    fn related_and_continuation() {
        let _g = serial();
        let dir = tmp("next");
        let compact = |id: &str| json!({"compactVideoRenderer": {"videoId": id, "title": {"simpleText": "t"}, "longBylineText": {"runs": [{"text": "ch"}]}, "lengthText": {"simpleText": "3:21"}, "thumbnail": thumbs(&[168, 336])}});
        let first = json!({"contents": {"twoColumnWatchNextResults": {"results": {"results": {"contents": [{"videoSecondaryInfoRenderer": {}}]}}, "secondaryResults": {"secondaryResults": {"results": [compact("r1"), compact("r2"), token("TOK1")]}}}}}).to_string();
        let second = json!({"onResponseReceivedEndpoints": [{"appendContinuationItemsAction": {"continuationItems": [compact("r3")]}}]}).to_string();
        let (base, seen) = server(vec![first, second]);
        let (c, _) = catalog(&base, &dir);
        let page = c.related("vid123").unwrap();
        assert_eq!(ids(&page), ["r1", "r2"]);
        assert_eq!(page.cards[0].thumbnail, "https://img.test/336.jpg");
        let more = c.next_page(&page).unwrap().unwrap();
        assert_eq!(ids(&more), ["r3"]);
        assert!(more.next.is_none());
        assert!(c.next_page(&more).unwrap().is_none());
        let s = seen.lock().unwrap();
        assert_eq!(s.len(), 2, "no request without a token");
        assert_eq!(s[0].path, "/youtubei/v1/next");
        assert_eq!(s[0].body["videoId"], "vid123");
        assert_eq!(s[1].path, s[0].path);
        assert_eq!(s[1].body["continuation"], "TOK1");
    }

    #[cfg(unix)]
    #[test]
    fn only_three_paths_one_helper_run_same_user_agent_no_cookie_in_log() {
        let _g = serial();
        let dir = tmp("paths");
        let g = grid(vec![video("a"), token("T")]);
        let w = watch_old();
        let lists = json!({"contents": [list_lockup("PL1", LIST, "watchEndpoint", "2 videos")]}).to_string();
        let (base, seen) = server(vec![g.clone(), g.clone(), g.clone(), lists, g.clone(), w, g]);
        let (c, lines) = catalog(&base, &dir);
        let p = c.home().unwrap();
        c.subscriptions().unwrap();
        c.search("x").unwrap();
        c.playlists().unwrap();
        c.playlist("PL1").unwrap();
        c.related("v").unwrap();
        c.next_page(&p).unwrap();
        let s = seen.lock().unwrap();
        assert_eq!(s.len(), 7);
        for r in s.iter() {
            assert!(["/youtubei/v1/browse", "/youtubei/v1/search", "/youtubei/v1/next"].contains(&r.path.as_str()), "{}", r.path);
            assert_eq!(r.ua, UA);
            assert_eq!(r.body["context"]["client"]["clientName"], "WEB");
            assert_eq!(r.body["context"]["client"]["clientVersion"], CV);
        }
        assert_eq!(runs(&dir), 1, "the helper runs once");
        assert!(lines.lock().unwrap().iter().all(|l| !l.contains("fakesecretvalue")));
    }

    #[cfg(unix)]
    #[test]
    fn no_helper_or_failed_helper_sends_nothing() {
        let _g = serial();
        let (base, seen) = server(vec![grid(vec![video("a")])]);
        let dir = tmp("nohelper");
        let missing = Config { base_url: base.clone(), helper: dir.join("none"), cookie: Some(COOKIE.into()) };
        let err = Catalog::new(missing).home().unwrap_err();
        assert_eq!(err, Error::NotInstalled);
        assert_eq!(err.to_string(), "YouTube 元件沒有安裝");
        let dir2 = tmp("failhelper");
        let failing = Config { base_url: base, helper: helper(&dir2, 3), cookie: Some(COOKIE.into()) };
        assert_eq!(Catalog::new(failing).home().unwrap_err(), Error::NotInstalled);
        assert!(seen.lock().unwrap().is_empty());
    }

    /// TD-YT-YTBG-PREWARM: a failed `prewarm` keeps nothing and sends nothing; the first request
    /// runs the helper once more.
    #[cfg(unix)]
    #[test]
    fn a_failed_prewarm_is_tried_again_by_the_first_request() {
        let _g = serial();
        let (base, seen) = server(vec![grid(vec![video("a")])]);
        let dir = tmp("prewarm");
        let (c, _) = catalog(&base, &dir);
        helper(&dir, 3);
        c.prewarm();
        assert_eq!(runs(&dir), 1);
        assert!(seen.lock().unwrap().is_empty());
        helper(&dir, 0);
        c.home().unwrap();
        assert_eq!(runs(&dir), 2);
        assert_eq!(seen.lock().unwrap().len(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn helper_without_client_version_sends_nothing() {
        let _g = serial();
        let (base, seen) = server(vec![grid(vec![video("a")])]);
        for (i, line) in [format!(r#"{{"user_agent":"{UA}"}}"#), format!(r#"{{"user_agent":"{UA}","client_version":""}}"#)].iter().enumerate() {
            let dir = tmp(&format!("nocv{i}"));
            let cfg = Config { base_url: base.clone(), helper: helper_line(&dir, 0, line), cookie: Some(COOKIE.into()) };
            let c = Catalog::new(cfg);
            let err = c.home().unwrap_err();
            assert_eq!(err, Error::ProtocolChanged("clientVersion".into()));
            assert!(err.to_string().contains("clientVersion"));
            // The answer is kept: asking again does not start the helper again.
            assert_eq!(c.home().unwrap_err(), err);
            assert_eq!(runs(&dir), 1);
        }
        assert!(seen.lock().unwrap().is_empty());
    }

    /// TD-LOGIN-LASTOK-YT: a logged-in answer records the time of YouTube; a `loggedOut` answer
    /// and the anonymous mode write nothing; the file has only the id and the time.
    #[cfg(unix)]
    #[test]
    fn logged_in_answer_records_last_ok_and_logged_out_or_anon_does_not() {
        let _g = serial();
        let dir = tmp("lastok");
        let p = dir.join(crate::login_lastok::FILE);
        crate::login_lastok::TEST_PATH.with(|t| *t.borrow_mut() = Some(p.clone()));
        let out = json!({"responseContext": {"mainAppWebResponseContext": {"loggedOut": true}}, "contents": {}}).to_string();
        let inn = json!({"responseContext": {"mainAppWebResponseContext": {"loggedOut": false}}, "contents": {}}).to_string();
        let (base, _) = server(vec![out.clone()]);
        let (c, _) = catalog(&base, &dir);
        let _ = c.home();
        assert!(!p.exists(), "loggedOut answer");
        let (base, _) = server(vec![inn.clone()]);
        let anon = Catalog::with_log(Config { base_url: base, helper: helper(&dir, 0), cookie: None }, Arc::new(|_: &str| {}));
        let _ = anon.home();
        assert!(!p.exists(), "anonymous mode");
        let (base, _) = server(vec![inn]);
        let (c, _) = catalog(&base, &dir);
        let _ = c.home();
        let text = std::fs::read_to_string(&p).unwrap();
        let v: Value = serde_json::from_str(&text).unwrap();
        let keys: Vec<_> = v.as_object().unwrap().keys().cloned().collect();
        assert_eq!(keys.len(), 2, "{text}");
        assert!(v["youtube"].as_u64().unwrap() > 1_700_000_000 && v["version"] == 1);
        crate::login_lastok::TEST_PATH.with(|t| *t.borrow_mut() = None);
    }

    /// REQ-YT-095 (1), (2), (3), (5): no cookie is the anonymous mode. Home and search are sent
    /// without `Cookie` and `Authorization`; subscriptions and playlists send nothing; the
    /// `visitorData` of the first answer goes into the later requests and not into the log.
    /// The helper's `visitor_data` is in the first request (body and `X-Goog-Visitor-Id`), not in a log.
    #[cfg(unix)]
    #[test]
    fn first_request_has_the_helper_visitor_data() {
        let _g = serial();
        let dir = tmp("firstvisitor");
        let first = json!({"contents": {"richGridRenderer": {"contents": [{"richItemRenderer": {"content": {"videoRenderer": video("h1")}}}]}}}).to_string();
        let (base, seen) = server(vec![first]);
        let lines: Arc<Mutex<Vec<String>>> = Arc::default();
        let l = lines.clone();
        let line = format!(r#"{{"user_agent":"{UA}","client_version":"{CV}","visitor_data":"FAKEvisitorFIRST"}}"#);
        let cfg = Config { base_url: base, helper: helper_line(&dir, 0, &line), cookie: Some("SAPISID=FAKEsid".into()) };
        let c = Catalog::with_log(cfg, Arc::new(move |s: &str| l.lock().unwrap().push(s.to_string())));
        assert_eq!(ids(&c.home().unwrap()), ["h1"]);
        let s = seen.lock().unwrap();
        assert_eq!(s[0].body["context"]["client"]["visitorData"], "FAKEvisitorFIRST");
        assert!(s[0].visitor_id);
        assert!(lines.lock().unwrap().iter().all(|l| !l.contains("FAKEvisitorFIRST")));
    }

    /// REQ-YT-100: the load-step lines of a home load, a second load, and a search.
    #[cfg(unix)]
    #[test]
    fn load_step_lines_are_in_order_and_hold_no_secret() {
        let _g = serial();
        let dir = tmp("loadsteps");
        let home = json!({"responseContext": {"visitorData": "FAKEvisitorLOAD"}, "contents": {"richGridRenderer": {"contents": [{"richItemRenderer": {"content": {"videoRenderer": video("h1")}}}]}}}).to_string();
        let search = json!({"contents": {"twoColumnSearchResultsRenderer": {"primaryContents": {"sectionListRenderer": {"contents": [{"itemSectionRenderer": {"contents": [{"videoRenderer": video("s1")}]}}]}}}}}).to_string();
        let (base, _seen) = server(vec![home.clone(), home.clone(), search, home]);
        let (c, lines) = catalog(&base, &dir);
        let steps = |lines: &Arc<Mutex<Vec<String>>>| -> Vec<(String, String, f64)> {
            let mut v = Vec::new();
            let all: Vec<String> = lines.lock().unwrap().drain(..).collect();
            assert!(all.iter().all(|l| !l.contains("FAKEvisitorLOAD") && !l.contains(COOKIE)), "{all:?}");
            for l in all.into_iter().filter(|l| l.starts_with("youtube load ")) {
                let f: Vec<&str> = l.split(' ').collect();
                assert_eq!(f.len(), 5, "{l}");
                let t = f[4].strip_prefix("t=").unwrap();
                assert_eq!(t.split('.').nth(1).map(str::len), Some(3), "{l}");
                v.push((f[2].strip_prefix("page=").unwrap().to_string(), f[3].strip_prefix("step=").unwrap().to_string(), t.parse().unwrap()));
            }
            v
        };
        c.home().unwrap();
        let first = steps(&lines);
        let names: Vec<&str> = first.iter().map(|(_, n, _)| n.as_str()).collect();
        assert_eq!(names, ["ytbg-start", "client-info", "po-token", "request", "response", "parsed"], "{first:?}");
        assert!(first.iter().all(|(p, _, _)| p == "home"));
        assert!(first.windows(2).all(|w| w[0].2 <= w[1].2), "{first:?}");
        // The seventh line, `first-card`, is the window's (browse_youtube tests).
        c.home().unwrap();
        let second: Vec<String> = steps(&lines).into_iter().map(|(_, n, _)| n).collect();
        assert_eq!(second, ["request", "response", "parsed"]);
        c.search("x").unwrap();
        let s = steps(&lines);
        assert!(s.iter().all(|(p, _, _)| p == "search") && s.len() == 3, "{s:?}");
        c.subscriptions().unwrap();
        assert!(steps(&lines).is_empty(), "other pages write no load line");
    }

    #[cfg(unix)]
    #[test]
    fn anonymous_mode_sends_no_cookie_and_keeps_visitor_in_memory() {
        let _g = serial();
        let dir = tmp("anon");
        let first = json!({"responseContext": {"visitorData": "FAKEvisitorVALUE"}, "contents": {"richGridRenderer": {"contents": [{"richItemRenderer": {"content": {"videoRenderer": video("h1")}}}]}}}).to_string();
        let search = json!({"contents": {"twoColumnSearchResultsRenderer": {"primaryContents": {"sectionListRenderer": {"contents": [{"itemSectionRenderer": {"contents": [{"videoRenderer": video("s1")}]}}]}}}}}).to_string();
        let (base, seen) = server(vec![first, search]);
        let lines: Arc<Mutex<Vec<String>>> = Arc::default();
        let l = lines.clone();
        let cfg = Config { base_url: base, helper: helper(&dir, 0), cookie: None };
        let c = Catalog::with_log(cfg, Arc::new(move |s: &str| l.lock().unwrap().push(s.to_string())));
        assert_eq!(ids(&c.home().unwrap()), ["h1"]);
        assert_eq!(ids(&c.search("x").unwrap()), ["s1"]);
        assert_eq!(c.subscriptions().unwrap_err(), Error::NotLoggedIn);
        assert_eq!(c.playlists().unwrap_err(), Error::NotLoggedIn);
        assert_eq!(c.playlist("PL1").unwrap_err(), Error::NotLoggedIn);
        let s = seen.lock().unwrap();
        assert_eq!(s.len(), 2, "no request for the pages that need the login");
        assert_eq!(s[0].path, "/youtubei/v1/browse");
        assert_eq!(s[1].path, "/youtubei/v1/search");
        assert!(s.iter().all(|r| !r.cookie && !r.auth));
        assert!(s[0].body["context"]["client"].get("visitorData").is_none());
        assert_eq!(s[1].body["context"]["client"]["visitorData"], "FAKEvisitorVALUE");
        let lines = lines.lock().unwrap();
        assert!(lines.iter().any(|l| l == "youtube mode=anon"));
        assert!(lines.iter().all(|l| !l.contains("FAKEvisitorVALUE")));
        drop(lines);
        for entry in std::fs::read_dir(&dir).unwrap() {
            let t = std::fs::read(entry.unwrap().path()).unwrap();
            assert!(!String::from_utf8_lossy(&t).contains("FAKEvisitorVALUE"));
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_cookie_goes_out_as_before_and_the_log_says_login() {
        let _g = serial();
        let dir = tmp("login-mode");
        let (base, seen) = server(vec![grid(vec![video("a")])]);
        let (c, lines) = catalog(&base, &dir);
        c.home().unwrap();
        assert!(seen.lock().unwrap().iter().all(|r| r.cookie && r.auth));
        assert!(lines.lock().unwrap().iter().any(|l| l == "youtube mode=login"));
    }

    /// The home without a recommendation: a nudge only, or no card. The text is shown and no
    /// other request is sent (no trending page).
    #[cfg(unix)]
    #[test]
    fn anonymous_home_without_recommendation_sends_one_request() {
        let _g = serial();
        let nudge = json!({"contents": {"richGridRenderer": {"contents": [{"feedNudgeRenderer": {}}]}}}).to_string();
        let empty = json!({"contents": {"richGridRenderer": {"contents": []}}}).to_string();
        for (name, home, fallback) in [("nudge", nudge, "nudge"), ("empty", empty, "empty")] {
            let dir = tmp(name);
            let (base, seen) = server(vec![home]);
            let lines: Arc<Mutex<Vec<String>>> = Arc::default();
            let l = lines.clone();
            let c = Catalog::with_log(Config { base_url: base, helper: helper(&dir, 0), cookie: None }, Arc::new(move |s: &str| l.lock().unwrap().push(s.to_string())));
            let page = c.home().unwrap();
            assert!(page.nudge && page.cards.is_empty(), "{name}");
            let s = seen.lock().unwrap();
            assert_eq!(s.len(), 1, "{name}: the home only");
            assert_eq!(s[0].body["browseId"], "FEwhat_to_watch");
            assert!(lines.lock().unwrap().iter().any(|l| *l == format!("youtube home fallback={fallback}")), "{name}");
        }
    }

    /// A home with cards has no fallback.
    #[cfg(unix)]
    #[test]
    fn home_with_cards_has_no_fallback() {
        let _g = serial();
        let dir = tmp("nofallback");
        let (base, seen) = server(vec![grid(vec![video("a")])]);
        let cfg = Config { base_url: base, helper: helper(&dir, 0), cookie: None };
        let page = Catalog::new(cfg).home().unwrap();
        assert!(!page.nudge);
        assert_eq!(seen.lock().unwrap().len(), 1);
    }

    /// The 4 kinds of answer: cards, empty from the service, unreadable, HTTP error. The log
    /// has the status, the renderer names and `loggedOut`, and no text of the answer.
    #[cfg(unix)]
    #[test]
    fn four_kinds_of_answer_and_the_log() {
        let _g = serial();
        let dir = tmp("four");
        let empty = r#"{"loggedOut":false,"contents":{"twoColumnBrowseResultsRenderer":{"x":{"richGridRenderer":{"contents":[{"adSlotRenderer":{}}]}}}}}"#.to_string();
        let off = r#"{"contents":{"richGridRenderer":{"contents":[]}},"msg":"觀看紀錄已關閉"}"#.to_string();
        let lockup = r#"{"contents":{"richGridRenderer":{"contents":[{"richItemRenderer":{"content":{"lockupViewModel":{"secret title":"SECRET"}}}}]}}}"#.to_string();
        let (base, _) = server(vec![grid(vec![video("a")]), empty, off, lockup, "{not json".to_string(), "status:503".to_string()]);
        let (c, lines) = catalog(&base, &dir);
        assert_eq!(ids(&c.home().unwrap()), ["a"]);
        let p = c.home().unwrap();
        assert!(p.cards.is_empty() && !p.history_off);
        let p = c.home().unwrap();
        assert!(p.cards.is_empty() && p.history_off);
        // Items of a renderer the catalog does not read: no card, not an error.
        assert!(c.home().unwrap().cards.is_empty());
        assert_eq!(c.home().unwrap_err(), Error::ProtocolChanged("response".into()));
        assert_eq!(c.home().unwrap_err(), Error::Http(503));
        let log = lines.lock().unwrap().join("\n");
        assert!(log.contains("status=200") && log.contains("status=503"), "{log}");
        assert!(log.contains("renderers=[") && log.contains("richGridRenderer:1") && log.contains("loggedOut=false"), "{log}");
        assert!(log.contains("lockupViewModel:1") && log.contains("loggedOut=none"), "{log}");
        assert!(!log.contains("SECRET") && !log.contains("secret title"), "{log}");
    }

    #[cfg(unix)]
    fn lockup(id: &str, kind: &str, badge: &str) -> Value {
        json!({"richItemRenderer": {"content": {"lockupViewModel": {
            "contentId": id,
            "contentType": kind,
            "contentImage": {"thumbnailViewModel": {
                "image": {"sources": [{"url": "https://img.test/small.jpg", "width": 336}, {"url": "https://img.test/big.jpg", "width": 1280}]},
                "overlays": [{"thumbnailBottomOverlayViewModel": {"badges": [{"thumbnailBadgeViewModel": {"text": badge, "badgeStyle": "THUMBNAIL_OVERLAY_BADGE_STYLE_DEFAULT"}}]}}]
            }},
            "metadata": {"lockupMetadataViewModel": {
                "title": {"content": format!("title {id}")},
                "metadata": {"contentMetadataViewModel": {"metadataRows": [
                    {"metadataParts": [{"text": {"content": "channel L"}}]},
                    {"metadataParts": [{"text": {"content": "5 views"}}, {"text": {"content": "2 days ago"}}]}
                ]}}
            }}
        }}}})
    }

    #[cfg(unix)]
    fn shape(body: &Value, kind: Kind, video_only: bool) -> (CardPage, String) {
        let lines: Arc<Mutex<Vec<String>>> = Arc::default();
        let l = lines.clone();
        let log: Log = Arc::new(move |s: &str| l.lock().unwrap().push(s.to_string()));
        let page = cards_page(&body.to_string(), kind, video_only, &log).unwrap();
        let text = lines.lock().unwrap().join("\n");
        (page, text)
    }

    #[cfg(unix)]
    fn chips() -> Value {
        let chip = |t: &str| json!({"chipCloudChipRenderer": {"navigationEndpoint": {"continuationCommand": {"token": t}}}});
        json!({"feedFilterChipBarRenderer": {"contents": [{"chipCloudChipRenderer": {"isSelected": true}}, chip("CHIP_A"), chip("CHIP_LAST")]}})
    }

    #[cfg(unix)]
    fn next_of(p: &CardPage) -> Option<&str> {
        p.next.as_ref().map(|n| n.token.as_str())
    }

    /// DEF-YT-HOME-MORE: the token of the grid, not of the last filter chip (`header` comes after
    /// `contents` in the alphabet). Home and subscriptions have this shape.
    #[cfg(unix)]
    #[test]
    fn next_is_the_grid_token_not_a_chip_token() {
        let item = |id: &str| json!({"richItemRenderer": {"content": {"videoRenderer": video(id)}}});
        let first = json!({"contents": {"twoColumnBrowseResultsRenderer": {"tabs": [{"tabRenderer": {"content": {"richGridRenderer": {
            "header": chips(), "contents": [item("a"), item("b"), token("GRID_NEXT")]}}}}]}}});
        let (p, log) = shape(&first, Kind::Browse, false);
        assert_eq!((ids(&p), next_of(&p)), (vec!["a", "b"], Some("GRID_NEXT")));
        assert!(log.contains("next_from=grid") && !log.contains("GRID_NEXT") && !log.contains("CHIP"), "{log}");
        // The last page: the chips are no next page.
        let last = json!({"contents": {"richGridRenderer": {"header": chips(), "contents": [item("z")]}}});
        let (p, log) = shape(&last, Kind::Browse, false);
        assert_eq!(next_of(&p), None);
        assert!(log.contains("next_from=none"), "{log}");
        // A chip was picked: two actions, the chip bar is the last one.
        let reload = json!({"onResponseReceivedActions": [
            {"reloadContinuationItemsCommand": {"continuationItems": [item("c"), token("GRID_3")]}},
            {"reloadContinuationItemsCommand": {"continuationItems": [chips()]}}]});
        let (p, log) = shape(&reload, Kind::Browse, false);
        assert_eq!((ids(&p), next_of(&p)), (vec!["c"], Some("GRID_3")));
        assert!(log.contains("actions=[reloadContinuationItemsCommand,reloadContinuationItemsCommand]") && log.contains("richItemRenderer:1"), "{log}");
        // A page with no card still has its token.
        let empty = json!({"onResponseReceivedActions": [{"appendContinuationItemsAction": {"continuationItems": [token("GRID_4")]}}]});
        let (p, _) = shape(&empty, Kind::Browse, false);
        assert_eq!((p.cards.len(), next_of(&p)), (0, Some("GRID_4")));
    }

    /// DEF-YT-HOME-MORE: search and one playlist use the same rule.
    #[cfg(unix)]
    #[test]
    fn next_of_search_and_playlist() {
        let sections = json!([{"itemSectionRenderer": {"contents": [{"videoRenderer": video("s1")}]}}, token("SEARCH_2")]);
        let first = json!({"contents": {"sectionListRenderer": {"contents": sections, "subMenu": {"searchSubMenuRenderer": {"groups": [{"x": {"continuationCommand": {"token": "FILTER"}}}]}}}}});
        let (p, _) = shape(&first, Kind::Search, true);
        assert_eq!((ids(&p), next_of(&p)), (vec!["s1"], Some("SEARCH_2")));
        // The chip bar of the search is in the `header` at the top of the answer.
        let mut chipped = first.clone();
        chipped["header"] = json!({"searchHeaderRenderer": {"chipBar": {"chipCloudRenderer": {"chips": [
            {"chipCloudChipRenderer": {"navigationEndpoint": {"continuationCommand": {"token": "CHIP_1"}}}},
            {"chipCloudChipRenderer": {"navigationEndpoint": {"continuationCommand": {"token": "CHIP_2"}}}}]}}}});
        let (p, log) = shape(&chipped, Kind::Search, true);
        assert_eq!((ids(&p), next_of(&p)), (vec!["s1"], Some("SEARCH_2")));
        assert!(log.contains("next_from=grid"), "{log}");
        let more = json!({"onResponseReceivedCommands": [{"appendContinuationItemsAction": {"continuationItems": sections}}]});
        let (p, log) = shape(&more, Kind::Search, true);
        assert_eq!((ids(&p), next_of(&p)), (vec!["s1"], Some("SEARCH_2")));
        assert!(log.contains("actions=[appendContinuationItemsAction]"), "{log}");
        // The token next to the videos, not the one of the section list around them.
        let mut v = video("p1");
        v["shortBylineText"] = json!({"simpleText": "ch"});
        let list = json!({"contents": {"sectionListRenderer": {"contents": [
            {"itemSectionRenderer": {"contents": [{"playlistVideoListRenderer": {"contents": [{"playlistVideoRenderer": v}, token("LIST_2")]}}]}},
            token("OUTER")]}}});
        let (p, _) = shape(&list, Kind::Browse, false);
        assert_eq!((ids(&p), next_of(&p)), (vec!["p1"], Some("LIST_2")));
    }

    #[cfg(unix)]
    fn lockup_grid(items: Vec<Value>) -> String {
        json!({"loggedOut": false, "contents": {"richGridRenderer": {"contents": items}}}).to_string()
    }

    /// REQ-YT-093: the resume second and the progress bar of a lockup card.
    #[cfg(unix)]
    #[test]
    fn lockup_card_has_resume_and_progress() {
        let mut v = lockup("r1", "LOCKUP_CONTENT_TYPE_VIDEO", "13:17");
        let l = v.pointer_mut("/richItemRenderer/content/lockupViewModel").unwrap();
        l["rendererContext"] = json!({"commandContext": {"onTap": {"innertubeCommand": {"watchEndpoint": {"startTimeSeconds": 430}}}}});
        l["contentImage"]["thumbnailViewModel"]["overlays"].as_array_mut().unwrap().push(json!({"thumbnailOverlayProgressBarViewModel": {"startPercent": 54}}));
        let c = card_of_lockup(v.pointer("/richItemRenderer/content/lockupViewModel").unwrap(), false).unwrap();
        assert_eq!((c.resume_secs, c.progress_pct, c.length_secs), (Some(430), Some(54), 797));
        let plain = lockup("r2", "LOCKUP_CONTENT_TYPE_VIDEO", "13:17");
        let c = card_of_lockup(plain.pointer("/richItemRenderer/content/lockupViewModel").unwrap(), false).unwrap();
        assert_eq!((c.resume_secs, c.progress_pct), (None, None));
    }

    /// REQ-YT-183 (a), (c), (f): the channel picture of a card, on the first page and on a next
    /// page; none without the field.
    #[cfg(unix)]
    #[test]
    fn lockup_card_has_the_channel_picture() {
        const SOURCES: &str = "/richItemRenderer/content/lockupViewModel/metadata/lockupMetadataViewModel";
        let with = |id: &str, sources: Value| {
            let mut v = lockup(id, "LOCKUP_CONTENT_TYPE_VIDEO", "10:29");
            v.pointer_mut(SOURCES).unwrap()["image"] = json!({"decoratedAvatarViewModel": {"avatar": {"avatarViewModel": {"image": {"sources": sources}}}}});
            v
        };
        let items = vec![
            with("one", json!([{"url": "https://img.test/a68.jpg", "width": 68, "height": 68}])),
            with("many", json!([{"url": "https://img.test/a176.jpg", "width": 176}, {"url": "https://img.test/a48.jpg", "width": 48}, {"url": "https://img.test/a88.jpg", "width": 88}])),
            with("empty", json!([])),
            with("no-url", json!([{"width": 68}])),
            lockup("none", "LOCKUP_CONTENT_TYPE_VIDEO", "10:29"),
        ];
        let want = [Some("https://img.test/a68.jpg"), Some("https://img.test/a48.jpg"), None, None, None];
        let first = json!({"contents": {"richGridRenderer": {"contents": items}}});
        let next = json!({"onResponseReceivedActions": [{"appendContinuationItemsAction": {"continuationItems": items}}]});
        for body in [first, next] {
            let (p, log) = shape(&body, Kind::Browse, false);
            assert_eq!(p.cards.iter().map(|c| c.avatar.as_deref()).collect::<Vec<_>>(), want);
            assert!(!log.contains("img.test"), "{log}");
        }
    }

    /// REQ-YT-161: the bar inside the bottom overlay, next to the length badge.
    #[cfg(unix)]
    #[test]
    fn lockup_card_has_progress_in_the_bottom_overlay() {
        let mut v = lockup("r1", "LOCKUP_CONTENT_TYPE_VIDEO", "10:29");
        let l = v.pointer_mut("/richItemRenderer/content/lockupViewModel").unwrap();
        l["contentImage"]["thumbnailViewModel"]["overlays"][0]["thumbnailBottomOverlayViewModel"]["progressBar"] = json!({"thumbnailOverlayProgressBarViewModel": {"startPercent": 25}});
        let c = card_of_lockup(l, false).unwrap();
        assert_eq!((c.resume_secs, c.progress_pct, c.length_secs), (None, Some(25), 629));
    }

    /// REQ-YT-160, 161: the same two fields from a `videoRenderer` (search results).
    #[cfg(unix)]
    #[test]
    fn video_card_has_resume_and_progress() {
        let of = |v: &Value| card(v).map(|c| (c.resume_secs, c.progress_pct)).unwrap();
        let mut v = video("s1");
        assert_eq!(of(&v), (None, None));
        v["isWatched"] = json!(true);
        assert_eq!(of(&v), (None, None), "watched without a percent: no bar");
        v["thumbnailOverlays"] = json!([
            {"thumbnailOverlayTimeStatusRenderer": {"style": "DEFAULT"}},
            {"thumbnailOverlayResumePlaybackRenderer": {"percentDurationWatched": 10}},
        ]);
        assert_eq!(of(&v), (None, Some(10)));
        v["navigationEndpoint"] = json!({"watchEndpoint": {"startTimeSeconds": 63}});
        assert_eq!(of(&v), (Some(63), Some(10)));
        for (bad, want) in [(json!(150), Some(100)), (json!("10"), None), (json!(-1), None), (json!(null), None)] {
            v["thumbnailOverlays"][1]["thumbnailOverlayResumePlaybackRenderer"]["percentDurationWatched"] = bad;
            assert_eq!(of(&v), (Some(63), want));
        }
    }

    /// REQ: the web format. Home and subscriptions read `lockupViewModel`; a playlist lockup is
    /// skipped and logged with its kind; items of no known renderer are an error.
    #[cfg(unix)]
    #[test]
    fn lockup_view_model_cards_home_and_subscriptions() {
        let _g = serial();
        let dir = tmp("lockup");
        let ok = |id: &str| lockup(id, "LOCKUP_CONTENT_TYPE_VIDEO", "12:34");
        let mut live = lockup("lv", "LOCKUP_CONTENT_TYPE_VIDEO", "LIVE");
        *live.pointer_mut("/richItemRenderer/content/lockupViewModel/contentImage/thumbnailViewModel/overlays/0/thumbnailBottomOverlayViewModel/badges/0/thumbnailBadgeViewModel/badgeStyle").unwrap() = json!("THUMBNAIL_OVERLAY_BADGE_STYLE_LIVE");
        let unknown = json!({"loggedOut": false, "contents": {"richGridRenderer": {"contents": [{"richItemRenderer": {"content": {"futureRenderer": {}}}}]}}}).to_string();
        let ads = json!({"contents": {"richGridRenderer": {"contents": [{"richItemRenderer": {"content": {"adSlotRenderer": {}}}}]}}}).to_string();
        let (base, _) = server(vec![
            lockup_grid(vec![ok("h1"), lockup("pl", "LOCKUP_CONTENT_TYPE_PLAYLIST", "9 videos"), live, json!({"richItemRenderer": {"content": {"adSlotRenderer": {}}}})]),
            lockup_grid(vec![ok("s1"), ok("s2")]),
            unknown,
            ads,
        ]);
        let (c, lines) = catalog(&base, &dir);
        let home = c.home().unwrap();
        assert_eq!(ids(&home), ["h1"]);
        assert_eq!(
            home.cards[0],
            Card { video_id: "h1".into(), title: "title h1".into(), channel: "channel L".into(), channel_id: None, length_secs: 754, thumbnail: "https://img.test/small.jpg".into(), views: "5 views".into(), published: "2 days ago".into(), resume_secs: None, progress_pct: None, avatar: None, members_only: false }
        );
        assert_eq!(ids(&c.subscriptions().unwrap()), ["s1", "s2"]);
        assert_eq!(c.home().unwrap_err(), Error::ProtocolChanged("renderer".into()));
        // Only an ad slot: the service answered with no video.
        assert!(c.home().unwrap().cards.is_empty());
        let log = lines.lock().unwrap().join("\n");
        assert!(log.contains("skipped lockup kinds=[LOCKUP_CONTENT_TYPE_PLAYLIST:1]"), "{log}");
        assert!(log.contains("live=1"), "{log}");
        assert!(log.contains("futureRenderer") || log.contains("richItemRenderer:1"), "{log}");
    }

    #[cfg(unix)]
    #[test]
    fn broken_answers_are_protocol_changed_with_the_field() {
        let _g = serial();
        let dir = tmp("broken");
        let mut no_id = video("x");
        no_id.as_object_mut().unwrap().remove("videoId");
        let mut bad_type = video("x");
        bad_type["videoId"] = json!(12345);
        let full = grid(vec![video("ok")]);
        let truncated = full[..full.len() - 10].to_string();
        let (base, _) = server(vec![grid(vec![no_id]), grid(vec![bad_type]), truncated]);
        let (c, _) = catalog(&base, &dir);
        assert_eq!(c.home().unwrap_err(), Error::ProtocolChanged("videoId".into()));
        assert_eq!(c.home().unwrap_err(), Error::ProtocolChanged("videoId".into()));
        let e = c.home().unwrap_err();
        assert_eq!(e, Error::ProtocolChanged("response".into()));
        assert!(e.to_string().contains("response"));
    }

    #[cfg(unix)]
    fn compact(id: &str) -> Value {
        json!({"compactVideoRenderer": {"videoId": id, "title": {"simpleText": "t"}, "longBylineText": {"runs": [{"text": "ch"}]}, "lengthText": {"simpleText": "3:21"}, "thumbnail": thumbs(&[168, 336])}})
    }

    /// The old shape: `videoSecondaryInfoRenderer` runs, chapters from the engagement panel,
    /// comments in `comment-item-section`.
    #[cfg(unix)]
    fn watch_old() -> String {
        let item = |t: &str, s: u64| json!({"macroMarkersListItemRenderer": {"title": {"simpleText": t}, "timeDescription": {"simpleText": "0:00"}, "onTap": {"watchEndpoint": {"startTimeSeconds": s}}}});
        json!({
            "contents": {"twoColumnWatchNextResults": {
                "results": {"results": {"contents": [
                    {"videoSecondaryInfoRenderer": {"description": {"runs": [{"text": "line one "}, {"text": "https://x.test/a", "navigationEndpoint": {}}, {"text": "\nline two"}]}}},
                    {"itemSectionRenderer": {"sectionIdentifier": "comment-item-section", "contents": [{"continuationItemRenderer": {"continuationEndpoint": {"continuationCommand": {"token": "CTOK"}}}}]}},
                ]}},
                "secondaryResults": {"secondaryResults": {"results": [compact("r1"), compact("r2"), token("RTOK")]}},
            }},
            "engagementPanels": [{"engagementPanelSectionListRenderer": {"content": {"macroMarkersListRenderer": {"contents": [item("Intro", 0), item("Middle", 61), item("End", 3700)]}}}}],
        })
        .to_string()
    }

    /// The new shape: structured description, chapters from the player bar, no secondary list
    /// token mix-up, comments with `commentViewModel` and `frameworkUpdates`.
    #[cfg(unix)]
    fn watch_new() -> String {
        let ch = |t: &str, ms: &str| json!({"chapterRenderer": {"title": {"simpleText": t}, "timeRangeStartMillis": ms}});
        json!({
            "contents": {"twoColumnWatchNextResults": {
                "results": {"results": {"contents": [
                    {"itemSectionRenderer": {"sectionIdentifier": "comment-item-section", "contents": [{"continuationItemRenderer": {"continuationEndpoint": {"continuationCommand": {"token": "CTOK2"}}}}]}},
                ]}},
                "secondaryResults": {"secondaryResults": {"results": [compact("n1")]}},
            }},
            "engagementPanels": [{"engagementPanelSectionListRenderer": {"content": {"structuredDescriptionContentRenderer": {"items": [{"expandableVideoDescriptionBodyRenderer": {"attributedDescriptionBodyText": {"content": "new description"}}}]}}}}],
            "playerOverlays": {"playerOverlayRenderer": {"decoratedPlayerBarRenderer": {"playerBar": {"multiMarkersPlayerBarRenderer": {"markersMap": [{"key": "DESCRIPTION_CHAPTERS", "value": {"chapters": [ch("A", "0"), ch("B", "30000"), ch("C", "95500")]}}]}}}}},
        })
        .to_string()
    }

    #[cfg(unix)]
    #[test]
    fn watch_old_shape() {
        let _g = serial();
        let dir = tmp("watch-old");
        let (base, seen) = server(vec![watch_old()]);
        let (c, lines) = catalog(&base, &dir);
        let w = c.watch("vid1").unwrap();
        assert_eq!(w.description, "line one https://x.test/a\nline two");
        assert_eq!(w.chapters, vec![
            Chapter { title: "Intro".into(), start_secs: 0, thumbnail: None },
            Chapter { title: "Middle".into(), start_secs: 61, thumbnail: None },
            Chapter { title: "End".into(), start_secs: 3700, thumbnail: None },
        ]);
        assert_eq!(w.related.cards.iter().map(|c| c.video_id.as_str()).collect::<Vec<_>>(), ["r1", "r2"]);
        assert_eq!(w.related.next.as_ref().unwrap().token, "RTOK", "the comment token is not the related token");
        assert_eq!(w.comments.as_deref(), Some("CTOK"));
        let s = seen.lock().unwrap();
        assert_eq!(s.len(), 1, "no comment request on watch");
        assert_eq!(s[0].path, "/youtubei/v1/next");
        assert!(lines.lock().unwrap().iter().any(|l| l == "[youtube] watch chapters=3 related=2 comments=有"));
    }

    /// REQ-YT-066 (9): only the renderer name (`adSlotRenderer`) makes an ad. A video with a
    /// sponsor title and badge stays in the related list, in both card formats.
    #[cfg(unix)]
    #[test]
    fn related_keeps_videos_that_look_like_ads() {
        let mut old = compact("C");
        old["compactVideoRenderer"]["title"] = json!({"simpleText": "贊助 C"});
        old["compactVideoRenderer"]["badges"] = json!([{"metadataBadgeRenderer": {"style": "BADGE_STYLE_TYPE_SIMPLE", "label": "贊助"}}]);
        let web = |id: &str| lockup(id, "LOCKUP_CONTENT_TYPE_VIDEO", "3:21")["richItemRenderer"]["content"].take();
        let mut new = web("C");
        new["lockupViewModel"]["metadata"]["lockupMetadataViewModel"]["title"]["content"] = json!("贊助 C");
        new["lockupViewModel"]["contentImage"]["thumbnailViewModel"]["overlays"][0]["thumbnailBottomOverlayViewModel"]["badges"]
            .as_array_mut()
            .unwrap()
            .insert(0, json!({"thumbnailBadgeViewModel": {"text": "贊助", "badgeStyle": "THUMBNAIL_OVERLAY_BADGE_STYLE_DEFAULT"}}));
        let ad = json!({"adSlotRenderer": {"fulfillmentContent": {"fulfilledLayout": {"someAdLayoutRenderer": {"videoId": "AD", "title": {"simpleText": "ad"}}}}}});
        let log: Log = Arc::new(|_: &str| {});
        for (a, b, c) in [(compact("A"), compact("B"), old), (web("A"), web("B"), new)] {
            let mut body = watch_web();
            body["contents"]["twoColumnWatchNextResults"]["secondaryResults"] = json!({"secondaryResults": {"results": [a, ad.clone(), b, c]}});
            let w = watch_of(&body.to_string(), &log).unwrap();
            assert_eq!(ids(&w.related), ["A", "B", "C"]);
            assert_eq!(w.related.cards[2].title, "贊助 C");
        }
    }

    /// REQ-YT-066 (i): a card inside an `adSlotRenderer` is an ad.
    #[cfg(unix)]
    #[test]
    fn related_drops_a_card_in_an_ad_slot() {
        let ad = json!({"adSlotRenderer": {"fulfillmentContent": {"fulfilledLayout": {"someAdLayoutRenderer": compact("AD")}}}});
        let log: Log = Arc::new(|_: &str| {});
        let mut body = watch_web();
        body["contents"]["twoColumnWatchNextResults"]["secondaryResults"] = json!({"secondaryResults": {"results": [compact("A"), ad, compact("B"), compact("C")]}});
        assert_eq!(ids(&watch_of(&body.to_string(), &log).unwrap().related), ["A", "B", "C"]);
    }

    /// DEF-YT-WATCH-CLIP: the chapter panel and the description panel have the same 7 items.
    #[test]
    fn chapters_in_two_panels_are_listed_once() {
        let items: Vec<Value> = (0..7u64)
            .map(|i| json!({"macroMarkersListItemRenderer": {"title": {"simpleText": format!("part {i}")}, "timeDescription": {"simpleText": "0:00"}, "onTap": {"watchEndpoint": {"startTimeSeconds": i * 60}}}}))
            .collect();
        let panel = |c: Value| json!({"engagementPanelSectionListRenderer": {"content": c}});
        let chapters = panel(json!({"macroMarkersListRenderer": {"contents": items.clone()}}));
        let description = panel(json!({"structuredDescriptionContentRenderer": {"items": [{"horizontalCardListRenderer": {"cards": items.clone()}}]}}));
        let want: Vec<Chapter> = (0..7u64).map(|i| Chapter { title: format!("part {i}"), start_secs: i * 60, thumbnail: None }).collect();
        // Either order of the panels.
        assert_eq!(chapters_of(&json!({"engagementPanels": [chapters.clone(), description.clone()]})).unwrap(), want);
        assert_eq!(chapters_of(&json!({"engagementPanels": [description.clone(), chapters]})).unwrap(), want);
        // No chapter panel: the repeated cards count once.
        assert_eq!(chapters_of(&json!({"engagementPanels": [description.clone(), description]})).unwrap(), want);
        // The current chapter at 0 s is the first one: only one item starts there.
        assert_eq!(want.iter().rposition(|c| c.start_secs == 0), Some(0));
    }

    #[cfg(unix)]
    #[test]
    fn watch_new_shape() {
        let _g = serial();
        let dir = tmp("watch-new");
        let (base, _) = server(vec![watch_new()]);
        let (c, _) = catalog(&base, &dir);
        let w = c.watch("vid2").unwrap();
        assert_eq!(w.description, "new description");
        assert_eq!(w.chapters.iter().map(|c| (c.title.as_str(), c.start_secs)).collect::<Vec<_>>(), [("A", 0), ("B", 30), ("C", 95)]);
        assert_eq!(w.related.cards.len(), 1);
        assert_eq!(w.comments.as_deref(), Some("CTOK2"));
    }

    fn time(text: &str, secs: u64) -> TextPart {
        TextPart::Time { text: text.into(), secs }
    }

    fn plain(text: &str) -> TextPart {
        TextPart::Text(text.into())
    }

    #[test]
    fn timestamps_of_a_text() {
        assert_eq!(text_parts("00:39 甲\n看1:02:03。"), [time("00:39", 39), plain(" 甲\n看"), time("1:02:03", 3723), plain("。")]);
        assert_eq!(text_parts("0:00-1:20 (101:05)"), [time("0:00", 0), plain("-"), time("1:20", 80), plain(" ("), time("101:05", 6065), plain(")")]);
        assert_eq!(text_parts("0:39: 乙"), [time("0:39", 39), plain(": 乙")]);
        assert!(text_parts("").is_empty());
        for s in ["16:9", "1:75", "1:234", "1:2:03", "1:02:03:04", "1234:56", "v1:20", "https://x.test/12:34", "10:30PM", "2026-12-25", "12:"] {
            assert_eq!(text_parts(s), [plain(s)], "{s}");
        }
    }

    /// The shape of the anonymous web answer of 2026-12-26, with made-up values.
    fn watch_web() -> Value {
        let run = |t: &str| json!({"text": t});
        let sort = |t: &str, on: bool, tok: &str| json!({"title": t, "selected": on, "serviceEndpoint": {"continuationCommand": {"token": tok}}});
        let panel = |id: &str, info: &str, items: Vec<Value>| json!({"engagementPanelSectionListRenderer": {"panelIdentifier": id, "header": {"engagementPanelTitleHeaderRenderer": {
            "contextualInfo": {"runs": [{"text": info}]}, "menu": {"sortFilterSubMenuRenderer": {"subMenuItems": items}}}}}});
        json!({
            "contents": {"twoColumnWatchNextResults": {"results": {"results": {"contents": [
                {"videoPrimaryInfoRenderer": {
                    "viewCount": {"videoViewCountRenderer": {"viewCount": {"simpleText": "觀看次數：1,234次"}}},
                    "dateText": {"simpleText": "2026年1月2日"},
                    "relativeDateText": {"simpleText": "3 天前"},
                    "superTitleLink": {"runs": [run("#TagA"), run(" "), run("#標籤"), run("#3 on Trending"), run("Somewhere")]},
                }},
                {"videoSecondaryInfoRenderer": {
                    "attributedDescription": {"content": "開場 00:39\n結尾 1:02:03"},
                    "owner": {"videoOwnerRenderer": {"thumbnail": thumbs(&[48, 176]), "subscriberCountText": {"simpleText": "105位訂閱者"}}},
                    "subscribeButton": {"subscribeButtonRenderer": {"subscribed": true}},
                }},
            ]}}}},
            "engagementPanels": [
                panel("engagement-panel-searchable-transcript", "x", vec![sort("中文", true, "LANG")]),
                panel("engagement-panel-comments-section", "5288", vec![sort("熱門", true, "TOP"), sort("最新", false, "NEW")]),
            ],
        })
    }

    #[test]
    fn meta_of_the_web_layout() {
        let log: Log = Arc::new(|_: &str| {});
        let w = watch_of(&watch_web().to_string(), &log).unwrap();
        assert_eq!(w.description, "開場 00:39\n結尾 1:02:03", "the plain text stays");
        let tag = |t: &str| Tag { text: t.into(), query: t.into() };
        let sort = |t: &str, token: &str, selected| CommentSort { title: t.into(), token: token.into(), selected };
        assert_eq!(w.meta, WatchMeta {
            views: Some("觀看次數：1,234次".into()),
            date: Some("2026年1月2日".into()),
            relative_date: Some("3 天前".into()),
            tags: vec![tag("#TagA"), tag("#標籤")],
            description: vec![plain("開場 "), time("00:39", 39), plain("\n結尾 "), time("1:02:03", 3723)],
            channel: None,
            channel_avatar: thumbnail(&json!({"thumbnail": thumbs(&[176])})),
            channel_id: None,
            subscribers: Some("105位訂閱者".into()),
            subscribed: true,
            comment_count: Some("5288".into()),
            comment_sorts: vec![sort("熱門", "TOP", true), sort("最新", "NEW", false)],
        });
        assert!(w.meta.channel_avatar.is_some());
    }

    #[test]
    fn channel_name_is_the_owner_title_text() {
        // Shorts cards have no channel name (REQ-YT-200): the answer's name is the fallback.
        let owner = json!({"videoSecondaryInfoRenderer": {"owner": {"videoOwnerRenderer": {"title": {"runs": [{"text": "頻道"}, {"text": "甲"}]}}}}});
        assert_eq!(meta_of(&owner, "").channel.as_deref(), Some("頻道甲"));
        let none = json!({"videoSecondaryInfoRenderer": {"owner": {"videoOwnerRenderer": {"title": {"runs": []}}}}});
        assert_eq!(meta_of(&none, "").channel, None, "an empty name is no name");
        assert_eq!(meta_of(&json!({}), "").channel, None);
    }

    #[test]
    fn meta_without_the_fields_is_empty() {
        let log: Log = Arc::new(|_: &str| {});
        let body = json!({"contents": {"twoColumnWatchNextResults": {"results": {"results": {"contents": [{"videoSecondaryInfoRenderer": {}}]}}}}});
        assert_eq!(watch_of(&body.to_string(), &log).unwrap().meta, WatchMeta::default());
    }

    #[test]
    fn chapter_card_has_its_picture() {
        let item = json!({"macroMarkersListItemRenderer": {"title": {"simpleText": "a"}, "timeDescription": {"simpleText": "0:40"}, "thumbnail": thumbs(&[168])}});
        let c = chapters_of(&json!({"macroMarkersListRenderer": {"contents": [item]}})).unwrap();
        assert_eq!(c[0].start_secs, 40);
        assert_eq!(c[0].thumbnail, thumbnail(&json!({"thumbnail": thumbs(&[168])})));
        assert!(c[0].thumbnail.is_some());
    }

    #[test]
    fn comment_labels_in_both_shapes() {
        let new = |k: &str, pinned: Value| json!({"commentThreadRenderer": {"commentViewModel": {"commentViewModel": {"commentKey": k, "pinnedText": pinned}}}});
        let payload = |k: &str, own: bool, avatar: &str| json!({"payload": {"commentEntityPayload": {"key": k,
            "author": {"displayName": "Fake Name", "isCreator": own, "avatarThumbnailUrl": avatar}, "properties": {"content": {"content": "t"}, "publishedTime": "1 小時前"}}}});
        let old = json!({"commentThreadRenderer": {"comment": {"commentRenderer": {
            "authorText": {"simpleText": "Fake Name"}, "contentText": {"simpleText": "t"}, "publishedTimeText": {"simpleText": "1 小時前"},
            "authorIsChannelOwner": true, "authorThumbnail": thumbs(&[48]), "pinnedCommentBadge": {"pinnedCommentBadgeRenderer": {"label": {"runs": [{"text": "置頂"}]}}}}}}});
        let p = comments_of(&json!({
            "x": {"continuationItems": [new("a", json!("已設為置頂")), new("b", Value::Null), old]},
            "mutations": [payload("a", true, "https://img.test/a"), payload("b", false, "")],
        }).to_string()).unwrap();
        let got: Vec<_> = p.comments.iter().map(|c| (c.by_channel, c.pinned.as_deref(), c.avatar.is_some())).collect();
        assert_eq!(got, [(true, Some("已設為置頂"), true), (false, None, false), (true, Some("置頂"), true)]);
        assert_eq!(p.comments[0].avatar.as_deref(), Some("https://img.test/a"));
    }

    #[cfg(unix)]
    #[test]
    fn watch_without_chapters_or_comments() {
        let _g = serial();
        let dir = tmp("watch-none");
        let body = json!({"contents": {"twoColumnWatchNextResults": {
            "results": {"results": {"contents": [{"videoSecondaryInfoRenderer": {}}]}},
            "secondaryResults": {"secondaryResults": {"results": [compact("r1")]}},
        }}}).to_string();
        let (base, _) = server(vec![body]);
        let (c, lines) = catalog(&base, &dir);
        let w = c.watch("v").unwrap_or_else(|e| panic!("{e:?}; log: {:?}", lines.lock().unwrap()));
        assert!(w.chapters.is_empty());
        assert!(w.comments.is_none());
        assert_eq!(w.description, "");
        assert!(lines.lock().unwrap().iter().any(|l| l == "[youtube] watch chapters=0 related=1 comments=無"));
        // No description anywhere: the field is named.
        let (base, _) = server(vec![json!({"contents": {}}).to_string()]);
        let (c, _) = catalog(&base, &dir);
        assert_eq!(c.watch("v").unwrap_err(), Error::ProtocolChanged("description".into()));
    }

    #[cfg(unix)]
    #[test]
    fn watch_then_related_sends_one_request() {
        let _g = serial();
        let dir = tmp("watch-related");
        let (base, seen) = server(vec![watch_old()]);
        let (c, _) = catalog(&base, &dir);
        let w = c.watch("vid1").unwrap();
        assert_eq!(c.related("vid1").unwrap(), w.related);
        assert_eq!(seen.lock().unwrap().len(), 1);
        c.related("other").unwrap();
        assert_eq!(seen.lock().unwrap().len(), 2, "another video needs its own request");
    }

    #[cfg(unix)]
    #[test]
    fn comments_old_shape_pages() {
        let _g = serial();
        let dir = tmp("comments-old");
        let thread = |a: &str, t: &str| json!({"commentThreadRenderer": {"comment": {"commentRenderer": {
            "authorText": {"simpleText": a}, "contentText": {"runs": [{"text": t}]}, "publishedTimeText": {"runs": [{"text": "2 days ago"}]}, "voteCount": {"simpleText": "5"}}},
            "replies": {"commentRepliesRenderer": {"contents": [token("REPLYTOK")]}}}});
        let first = json!({"onResponseReceivedEndpoints": [
            {"reloadContinuationItemsCommand": {"continuationItems": [{"commentsHeaderRenderer": {}}]}},
            {"reloadContinuationItemsCommand": {"continuationItems": [thread("Fake Name Q", "hello"), thread("Fake Name R", "world"), token("PAGE2")]}},
        ]}).to_string();
        let last = json!({"onResponseReceivedEndpoints": [{"appendContinuationItemsAction": {"continuationItems": [thread("Fake Name S", "bye")]}}]}).to_string();
        let (base, seen) = server(vec![first, last]);
        let (c, lines) = catalog(&base, &dir);
        let p = c.comments("CTOK").unwrap();
        assert_eq!(p.comments[0], Comment { author: "Fake Name Q".into(), text: "hello".into(), published: "2 days ago".into(), likes: "5".into(), avatar: None, by_channel: false, pinned: None });
        assert_eq!(p.comments.len(), 2);
        assert_eq!(p.next.as_deref(), Some("PAGE2"), "the reply token is not the next page");
        let q = c.comments("PAGE2").unwrap();
        assert_eq!(q.comments.len(), 1);
        assert!(q.next.is_none());
        let s = seen.lock().unwrap();
        assert_eq!(s[0].path, "/youtubei/v1/next");
        assert_eq!(s[0].body["continuation"], "CTOK");
        let l = lines.lock().unwrap();
        assert!(l.iter().any(|x| x == "[youtube] comments page n=2 more=有"));
        assert!(l.iter().any(|x| x == "[youtube] comments page n=1 more=無"));
        assert_eq!(l.iter().filter(|x| x.contains("Fake Name") || x.contains("hello")).count(), 0, "no author or text in the log");
    }

    #[cfg(unix)]
    #[test]
    fn comments_new_shape() {
        let _g = serial();
        let dir = tmp("comments-new");
        let thread = |k: &str| json!({"commentThreadRenderer": {"commentViewModel": {"commentViewModel": {"commentKey": k}}}});
        let payload = |k: &str, a: &str, t: &str| json!({"entityKey": k, "payload": {"commentEntityPayload": {"key": k,
            "author": {"displayName": a}, "properties": {"content": {"content": t}, "publishedTime": "1 hour ago"}, "toolbar": {"likeCountNotliked": " "}}}});
        let body = json!({
            "onResponseReceivedEndpoints": [{"reloadContinuationItemsCommand": {"continuationItems": [thread("k2"), thread("k1")]}}],
            "frameworkUpdates": {"entityBatchUpdate": {"mutations": [payload("k1", "Fake Name A", "first"), payload("k2", "Fake Name B", "second")]}},
        }).to_string();
        let (base, _) = server(vec![body]);
        let (c, _) = catalog(&base, &dir);
        let p = c.comments("T").unwrap();
        assert_eq!(p.comments.iter().map(|c| c.text.as_str()).collect::<Vec<_>>(), ["second", "first"], "thread order");
        assert_eq!(p.comments[0].likes, "");
        assert!(p.next.is_none());
        let (base, _) = server(vec![json!({"x": 1}).to_string()]);
        let (c, _) = catalog(&base, &dir);
        assert_eq!(c.comments("T").unwrap_err(), Error::ProtocolChanged("continuationItems".into()));
    }

    #[cfg(unix)]
    #[test]
    fn one_bad_card_is_dropped_all_bad_is_an_error() {
        let _g = serial();
        let dir = tmp("drop");
        let mut bad = video("bad");
        bad.as_object_mut().unwrap().remove("lengthText");
        let mut bare = video("ok2");
        bare.as_object_mut().unwrap().remove("viewCountText");
        bare.as_object_mut().unwrap().remove("publishedTimeText");
        let (base, _) = server(vec![grid(vec![video("ok1"), bad.clone(), bare]), grid(vec![bad])]);
        let (c, lines) = catalog(&base, &dir);
        let p = c.home().unwrap();
        assert_eq!(ids(&p), ["ok1", "ok2"]);
        assert_eq!((p.cards[1].views.as_str(), p.cards[1].published.as_str()), ("", ""));
        assert!(lines.lock().unwrap().iter().any(|l| l == "[youtube] catalog dropped n=1"));
        assert_eq!(c.home().unwrap_err(), Error::ProtocolChanged("lengthText".into()));
    }

    #[test]
    fn authorization_formats() {
        assert!(authorization(COOKIE, 1).unwrap().starts_with("SAPISIDHASH 1_"));
        assert!(!authorization(COOKIE, 1).unwrap().contains("1PHASH"));
        assert!(authorization("SID=1", 1).is_none());
        let a = authorization("SAPISID=fa; __Secure-1PAPISID=fb; __Secure-3PAPISID=fc", 7).unwrap();
        let parts: Vec<&str> = a.split(' ').collect();
        assert_eq!(parts.len(), 6, "{}", parts.len());
        assert_eq!((parts[0], parts[2], parts[4]), ("SAPISIDHASH", "SAPISID1PHASH", "SAPISID3PHASH"));
        assert!(parts[1] != parts[3] && parts[3] != parts[5]);
    }

    #[test]
    fn identity_has_client_headers_and_context() {
        let (h, ctx) = identity("2.2026.1", Some("FAKEvisitor"), Some("SAPISID=fa"), 5);
        let get = |k: &str| h.iter().find(|(n, _)| *n == k).map(|(_, v)| v.as_str());
        assert_eq!(get("X-Youtube-Client-Name"), Some("1"));
        assert_eq!(get("X-Youtube-Client-Version"), Some("2.2026.1"));
        assert_eq!(get("X-Goog-Visitor-Id"), Some("FAKEvisitor"));
        assert!(get("Authorization").unwrap().starts_with("SAPISIDHASH 5_"));
        assert_eq!(ctx["client"]["visitorData"], "FAKEvisitor");
        assert_eq!(ctx["client"]["clientName"], "WEB");
        assert_eq!(ctx["client"]["clientVersion"], "2.2026.1");
        let (h, ctx) = identity("2.2026.1", None, Some("SID=1"), 5);
        assert!(!h.iter().any(|(n, _)| *n == "X-Goog-Visitor-Id" || *n == "Authorization"));
        let (h, _) = identity("2.2026.1", None, None, 5);
        assert!(!h.iter().any(|(n, _)| *n == "Authorization" || *n == "X-Goog-AuthUser"));
        assert!(ctx["client"].get("visitorData").is_none());
    }

    #[cfg(unix)]
    #[test]
    fn only_shorts_is_an_empty_answer_not_a_format_change() {
        let _g = serial();
        let dir = tmp("shorts");
        let reel = json!({"loggedOut": false, "contents": {"richGridRenderer": {"contents": [
            {"richItemRenderer": {"content": {"reelItemRenderer": {"videoId": "s"}}}},
            {"richItemRenderer": {"content": {"shortsLockupViewModel": {}}}}]}}})
        .to_string();
        let (base, _) = server(vec![reel]);
        let (c, _) = catalog(&base, &dir);
        assert!(c.home().unwrap().cards.is_empty());
    }

    /// REQ-YT-094 (decision 209): `loggedOut` true in the response context keeps the cards and
    /// sets `logged_out` (the first boolean elsewhere in the answer does not count).
    #[test]
    fn signed_out_signal() {
        let out = json!({"responseContext": {"mainAppWebResponseContext": {"loggedOut": true}}, "contents": {}});
        assert!(signed_out(&out));
        let lines: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let l2 = lines.clone();
        let log: Log = Arc::new(move |s: &str| l2.lock().unwrap().push(s.to_string()));
        let page = cards_page(&out.to_string(), Kind::Browse, false, &log).unwrap();
        assert!(page.logged_out);
        assert!(lines.lock().unwrap().iter().any(|l| l == "[youtube] service=youtube logged_out=1"));
        let inn = json!({"responseContext": {"mainAppWebResponseContext": {"loggedOut": false}}});
        assert!(!signed_out(&inn) && !signed_out(&json!({"loggedOut": true})));
        assert!(!cards_page(&inn.to_string(), Kind::Browse, false, &log).unwrap().logged_out);
    }

    fn panel(index: u64, total: u64, infinite: bool, ids: &[&str]) -> Value {
        let items: Vec<Value> = ids.iter().map(|i| json!({"playlistPanelVideoRenderer": {"videoId": i, "title": {"simpleText": format!("t-{i}")}, "shortBylineText": {"runs": [{"text": "ch"}]}}})).collect();
        json!({"contents": {"twoColumnWatchNextResults": {"playlist": {"playlist": {"currentIndex": index, "totalVideos": total, "isInfinite": infinite, "contents": items}}}}})
    }

    #[test]
    fn playlist_panel_gives_the_next_video_until_the_last() {
        let ids = ["a", "b", "c"];
        let p = playlist_of(&panel(0, 3, false, &ids)).unwrap();
        assert_eq!((p.current_index, p.total, p.infinite), (0, 3, false));
        assert_eq!(p.next_after("a").map(|(n, i)| (n, i.video_id.as_str(), i.title.as_str(), i.channel.as_str())), Some((1, "b", "t-b", "ch")));
        let p = playlist_of(&panel(1, 3, false, &ids)).unwrap();
        assert_eq!(p.next_after("b").map(|(n, i)| (n, i.video_id.as_str())), Some((2, "c")));
        let last = playlist_of(&panel(2, 3, false, &ids)).unwrap();
        assert!(last.next_after("c").is_none(), "the last video has no next");
        let mix = playlist_of(&panel(0, 3, true, &ids)).unwrap();
        assert!(mix.next_after("a").is_none(), "a mix has no end and no next");
    }

    /// REQ-YT-190, REQ-YT-193 (b): the badge style marks a video of an ordinary list, and the next
    /// and the previous video go past the marked ones with the right index.
    #[test]
    fn playlist_panel_skips_the_members_only_videos() {
        let mut v = panel(10, 14, false, &["a", "m1", "m2", "b"]);
        let list = v.pointer_mut("/contents/twoColumnWatchNextResults/playlist/playlist/contents").unwrap();
        for (i, style) in [(0, "BADGE_STYLE_TYPE_SIMPLE"), (1, "BADGE_STYLE_TYPE_MEMBERS_ONLY"), (2, "BADGE_STYLE_TYPE_MEMBERS_ONLY")] {
            list[i]["playlistPanelVideoRenderer"]["badges"] = json!([{"metadataBadgeRenderer": {"style": style, "label": "Members only"}}]);
        }
        let p = playlist_of(&v).unwrap();
        assert_eq!(p.items.iter().map(|i| i.members_only).collect::<Vec<_>>(), [false, true, true, false]);
        assert_eq!(p.next_after("a").map(|(n, i)| (n, i.video_id.as_str())), Some((13, "b")));
        let last = PlaylistPos { current_index: 13, ..p.clone() };
        assert_eq!(last.prev_before("b").map(|(n, i)| (n, i.video_id.as_str())), Some((10, "a")));
        assert!(PlaylistPos { total: 13, ..p }.next_after("a").is_none(), "past the end of the list");
    }

    /// REQ-YT-190 (c): a `UUMO` list marks all its videos, without a badge.
    #[cfg(unix)]
    #[test]
    fn playlist_panel_of_a_members_list() {
        let _g = serial();
        for (id, members) in [("UUMOfake", true), ("PLfake", false)] {
            let dir = tmp("panel-members");
            let mut body = watch_web();
            let list = panel(0, 3, false, &["a", "b", "c"]);
            body["contents"]["twoColumnWatchNextResults"]["playlist"] = list["contents"]["twoColumnWatchNextResults"]["playlist"].clone();
            let (base, _) = server(vec![body.to_string()]);
            let (c, _) = catalog(&base, &dir);
            let p = c.watch_in("a", Some(id)).unwrap().playlist.unwrap();
            assert_eq!(p.items.iter().map(|i| i.members_only).collect::<Vec<_>>(), [members; 3], "{id}");
            assert_eq!(p.next_after("a").is_none(), members, "{id}");
        }
    }

    #[test]
    fn no_playlist_panel_means_no_playlist() {
        assert!(playlist_of(&json!({"contents": {"twoColumnWatchNextResults": {"results": {}}}})).is_none());
        let no_index = json!({"contents": {"twoColumnWatchNextResults": {"playlist": {"playlist": {"totalVideos": 3}}}}});
        assert!(playlist_of(&no_index).is_none());
    }

    /// A home answer with `n` chips (the first one selected, without a token) and one card.
    #[cfg(unix)]
    fn home_with_chips(n: usize) -> String {
        let list: Vec<Value> = (0..n)
            .map(|i| match i {
                0 => json!({"chipCloudChipRenderer": {"text": {"runs": [{"text": "標籤文字0"}]}, "isSelected": true}}),
                _ => json!({"chipCloudChipRenderer": {"text": {"simpleText": format!("標籤文字{i}")}, "navigationEndpoint": {"continuationCommand": {"token": format!("CHIP_{i}")}}}}),
            })
            .collect();
        let mut v: Value = serde_json::from_str(&grid(vec![video("h1"), token("GRID_2")])).unwrap();
        v["contents"]["twoColumnBrowseResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]["richGridRenderer"]["header"] = json!({"feedFilterChipBarRenderer": {"contents": list}});
        v.to_string()
    }

    /// The answer to a chip: 24 cards and `last`.
    #[cfg(unix)]
    fn chip_reply(last: Option<Value>) -> String {
        let mut items: Vec<Value> = (0..24).map(|i| json!({"richItemRenderer": {"content": {"videoRenderer": video(&format!("c{i}"))}}})).collect();
        items.extend(last);
        json!({"onResponseReceivedActions": [{"reloadContinuationItemsCommand": {"targetId": "browse-feedFEwhat_to_watch", "slot": "RELOAD_CONTINUATION_SLOT_BODY", "continuationItems": items}}]}).to_string()
    }

    /// REQ-YT-130: the chips of the home, one `browse` with only the token for a chip, the next
    /// page from the last item only, and no token or chip text in the log.
    #[cfg(unix)]
    #[test]
    fn chips_of_the_home_and_the_cards_of_a_chip() {
        let _g = serial();
        let dir = tmp("chips");
        // A section with a token of its own is not the next page of the chip.
        let section = json!({"richSectionRenderer": {"content": {"richShelfRenderer": {"contents": [token("SHELF")]}}}});
        let (base, seen) = server(vec![home_with_chips(18), chip_reply(Some(token("NEXT_OF_CHIP"))), chip_reply(Some(section)), chip_reply(None), "{}".into(), grid(vec![video("h1")])]);
        let (c, lines) = catalog(&base, &dir);
        let home = c.home().unwrap();
        assert_eq!(home.chips.iter().map(|c| c.text.clone()).collect::<Vec<_>>(), (0..18).map(|i| format!("標籤文字{i}")).collect::<Vec<_>>());
        assert_eq!(home.chips.iter().map(|c| c.selected).collect::<Vec<_>>(), (0..18).map(|i| i == 0).collect::<Vec<_>>());
        assert_eq!((home.chips[0].token.as_deref(), home.chips[2].token.as_deref()), (None, Some("CHIP_2")));
        assert_eq!(next_of(&home), Some("GRID_2"));
        let page = c.chip(home.chips[2].token.as_deref().unwrap()).unwrap();
        assert_eq!((page.cards.len(), next_of(&page), page.chips.len()), (24, Some("NEXT_OF_CHIP"), 0));
        for _ in 0..2 {
            let page = c.chip("CHIP_3").unwrap();
            assert_eq!((page.cards.len(), next_of(&page)), (24, None));
        }
        assert_eq!(c.chip("CHIP_4").unwrap_err(), protocol("reloadContinuationItemsCommand"));
        // No bar: no chips, no error.
        assert_eq!(c.home().unwrap().chips, []);
        let s = seen.lock().unwrap();
        assert_eq!(s.len(), 6);
        assert_eq!(s[1].path, "/youtubei/v1/browse");
        assert_eq!(s[1].body["continuation"], "CHIP_2");
        assert_eq!(s[1].body.as_object().unwrap().keys().collect::<Vec<_>>(), ["context", "continuation"]);
        let log = lines.lock().unwrap().join("\n");
        assert!(log.contains("youtube chips n=18 selected=0") && log.contains("youtube chips n=0 selected=none"), "{log}");
        assert!(!log.contains("CHIP_") && !log.contains("NEXT_OF_CHIP") && !log.contains("標籤文字"), "{log}");
    }

    fn channel_link(id: &str) -> Value {
        json!({ "browseEndpoint": { "browseId": id } })
    }

    /// A channel answer with the tabs `(last part of the address, shown name)`.
    fn channel_page(tabs: &[(&str, &str)], content: Value) -> Value {
        let tabs: Vec<Value> = tabs
            .iter()
            .map(|(path, name)| {
                let end = json!({"commandMetadata": {"webCommandMetadata": {"url": format!("/@fake/{path}")}}, "browseEndpoint": {"browseId": "UCfake", "params": format!("P-{path}")}});
                json!({ if *path == "search" { "expandableTabRenderer" } else { "tabRenderer" }: {"title": name, "endpoint": end}})
            })
            .collect();
        let part = |t: &str| json!({"text": {"content": t}});
        json!({
            "header": {"pageHeaderRenderer": {"content": {"pageHeaderViewModel": {
                "title": {"dynamicTextViewModel": {"text": {"content": "頻道甲"}}},
                "image": {"decoratedAvatarViewModel": {"avatar": {"avatarViewModel": {"image": {"sources": [{"url": "https://img.test/a72.jpg", "width": 72}, {"url": "https://img.test/a160.jpg", "width": 160}]}}}}},
                "metadata": {"contentMetadataViewModel": {"metadataRows": [{"metadataParts": [part("@fake")]}, {"metadataParts": [part("1.26M subscribers"), part("1.5K videos")]}]}},
                "description": {"descriptionPreviewViewModel": {"description": {"content": "說明文字"}}},
                "actions": {"flexibleActionsViewModel": {"actionsRows": [{"actions": [{"subscribeButtonViewModel": {"stateEntityStoreKey": "K1", "unsubscribeButtonContent": {"subscribeState": {"key": "K1", "subscribed": true}}}}]}]}},
            }}}},
            "contents": {"twoColumnBrowseResultsRenderer": {"tabs": tabs}},
            "extra": content,
        })
    }

    const ALL_TABS: [(&str, &str); 8] = [("featured", "Home"), ("videos", "Videos"), ("shorts", "Shorts"), ("streams", "Live"), ("podcasts", "Podcasts"), ("playlists", "Playlists"), ("posts", "Posts"), ("search", "Search")];

    /// REQ-YT-171 (1), (2), REQ-YT-172 (1): the header fields as they are, and 2 of the 8 tabs.
    #[test]
    fn channel_header_and_tabs() {
        let c = channel_of(&channel_page(&ALL_TABS, Value::Null)).unwrap();
        assert_eq!((c.name.as_deref(), c.handle.as_deref(), c.avatar.as_deref()), (Some("頻道甲"), Some("@fake"), Some("https://img.test/a160.jpg")));
        assert_eq!(c.facts, ["1.26M subscribers", "1.5K videos"]);
        assert_eq!(c.tabs.iter().map(|t| (t.kind, t.title.as_str(), t.browse_id.as_str(), t.params.as_str())).collect::<Vec<_>>(), [(ChannelTabKind::Videos, "Videos", "UCfake", "P-videos"), (ChannelTabKind::Playlists, "Playlists", "UCfake", "P-playlists")]);
        // Another language: the same tabs, with its names.
        let c = channel_of(&channel_page(&[("playlists", "影片"), ("videos", "Vidéos")], Value::Null)).unwrap();
        assert_eq!(c.tabs.iter().map(|t| (t.kind, t.title.as_str())).collect::<Vec<_>>(), [(ChannelTabKind::Playlists, "影片"), (ChannelTabKind::Videos, "Vidéos")]);
        // What is not there is empty.
        let mut v = channel_page(&[("featured", "Home")], Value::Null);
        v.pointer_mut("/header/pageHeaderRenderer/content/pageHeaderViewModel/metadata/contentMetadataViewModel/metadataRows/1/metadataParts").unwrap().as_array_mut().unwrap().pop();
        let c = channel_of(&v).unwrap();
        assert_eq!((c.facts, c.tabs), (vec!["1.26M subscribers".to_string()], vec![]));
        v["header"] = Value::Null;
        v["metadata"] = json!({"channelMetadataRenderer": {"title": "名稱"}});
        assert_eq!(channel_of(&v).unwrap(), ChannelInfo { name: Some("名稱".into()), ..ChannelInfo::default() });
        assert_eq!(channel_of(&json!({"contents": {}})).unwrap_err(), protocol("tabs"));
    }

    /// REQ-YT-171 (d): only the state that the button names counts.
    #[test]
    fn channel_subscribed_state() {
        let state = |key: &str, on: bool| {
            let mut v = channel_page(&ALL_TABS, Value::Null);
            v["frameworkUpdates"] = json!({"entityBatchUpdate": {"mutations": [{"payload": {"subscriptionStateEntity": {"key": key, "subscribed": on}}}]}});
            channel_of(&v).unwrap().subscribed
        };
        assert_eq!([state("K1", true), state("K1", false), state("K2", true)], [true, false, false]);
        assert!(!channel_of(&channel_page(&ALL_TABS, Value::Null)).unwrap().subscribed, "no state in the answer");
    }

    #[cfg(unix)]
    fn channel_card(id: &str, rows: &[&[&str]]) -> Value {
        let rows: Vec<Value> = rows.iter().map(|r| json!({"metadataParts": r.iter().map(|t| json!({"text": {"content": t}})).collect::<Vec<_>>()})).collect();
        json!({"richItemRenderer": {"content": {"lockupViewModel": {
            "contentId": id,
            "contentType": "LOCKUP_CONTENT_TYPE_VIDEO",
            "contentImage": {"thumbnailViewModel": {"image": {"sources": [{"url": "https://img.test/v.jpg", "width": 320}]}, "overlays": [{"thumbnailBottomOverlayViewModel": {"badges": [{"thumbnailBadgeViewModel": {"text": "12:34"}}]}}]}},
            "metadata": {"lockupMetadataViewModel": {"title": {"content": format!("title {id}")}, "metadata": {"contentMetadataViewModel": {"metadataRows": rows}}}},
        }}}})
    }

    #[cfg(unix)]
    fn list_card(id: &str, kind: &str) -> Value {
        json!({"lockupViewModel": {
            "contentId": id,
            "contentType": kind,
            "contentImage": {"collectionThumbnailViewModel": {"primaryThumbnail": {"thumbnailViewModel": {
                "image": {"sources": [{"url": format!("https://img.test/{id}.jpg"), "width": 480}]},
                "overlays": [{"thumbnailOverlayBadgeViewModel": {"thumbnailBadges": [{"thumbnailBadgeViewModel": {"text": "95 部影片"}}]}}],
            }}}},
            "metadata": {"lockupMetadataViewModel": {"title": {"content": format!("title {id}")}}},
        }})
    }

    /// REQ-YT-170 (1), (2), (4), REQ-YT-173 (1), (2): the requests of the channel page and of its
    /// videos tab, without a login.
    #[cfg(unix)]
    #[test]
    fn channel_requests_and_video_pages() {
        let _g = serial();
        let dir = tmp("channel");
        let page = |from: usize, next: Option<&str>| -> Vec<Value> {
            let cards = (from..from + 30).map(|n| channel_card(&format!("v{n}"), &[&["37 views", "1mo ago"]]));
            cards.chain(next.map(token)).collect()
        };
        let mut first = page(0, Some("C2"));
        // A video of 2 channels has their names above the views.
        first[4] = channel_card("v4", &[&["甲 和 乙"], &["5 views", "2d ago"]]);
        first.insert(1, json!({"richItemRenderer": {"content": {"adSlotRenderer": {"x": channel_card("ad", &[&["1", "2"]])}}}}));
        let videos = channel_page(&ALL_TABS, json!({"richGridRenderer": {"contents": first}}));
        let more = json!({"onResponseReceivedActions": [{"appendContinuationItemsAction": {"continuationItems": page(30, None)}}]});
        let (base, seen) = server(vec![channel_page(&ALL_TABS, Value::Null).to_string(), videos.to_string(), more.to_string()]);
        let cfg = Config { base_url: base, helper: helper(&dir, 0), cookie: None };
        let c = Catalog::with_log(cfg, Arc::new(|_: &str| {}));
        let info = c.channel("UCfake").unwrap();
        let p = c.channel_videos(&info.tabs[0]).unwrap();
        let q = c.next_page(&p).unwrap().unwrap();
        assert_eq!(ids(&p), (0..30).map(|n| format!("v{n}")).collect::<Vec<_>>());
        assert_eq!(ids(&q), (30..60).map(|n| format!("v{n}")).collect::<Vec<_>>());
        for (card, views, age) in [(&p.cards[0], "37 views", "1mo ago"), (&p.cards[4], "5 views", "2d ago"), (&q.cards[29], "37 views", "1mo ago")] {
            assert_eq!((card.channel.as_str(), card.length_secs, card.views.as_str(), card.published.as_str()), ("", 754, views, age));
        }
        assert_eq!(c.next_page(&q).unwrap(), None, "no token: no request");
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 3);
        assert!(seen.iter().all(|s| s.path == "/youtubei/v1/browse" && !s.cookie && !s.auth));
        let body = |i: usize| ["browseId", "params", "continuation"].map(|k| seen[i].body.get(k).and_then(Value::as_str));
        assert_eq!([body(0), body(1), body(2)], [[Some("UCfake"), None, None], [Some("UCfake"), Some("P-videos"), None], [None, None, Some("C2")]]);
    }

    /// REQ-YT-172 (3): the renderers of the playlists tab as the service sends them:
    /// `sectionListRenderer`, `itemSectionRenderer`, `gridRenderer`, `lockupViewModel`. A public
    /// list needs no login.
    #[cfg(unix)]
    #[test]
    fn channel_playlist_pages() {
        let _g = serial();
        let dir = tmp("channel-lists");
        let grid = |items: Vec<Value>| json!({"sectionListRenderer": {"contents": [{"itemSectionRenderer": {"contents": [{"gridRenderer": {"items": items}}]}}]}});
        let list = "LOCKUP_CONTENT_TYPE_PLAYLIST";
        let first = channel_page(&ALL_TABS, grid(vec![list_card("PL1", list), list_card("PLpod", "LOCKUP_CONTENT_TYPE_PODCAST"), list_card("PL2", list), token("L2")]));
        let more = json!({"onResponseReceivedActions": [{"appendContinuationItemsAction": {"continuationItems": [list_card("PL3", list)]}}]});
        let videos = json!({"contents": {"x": [{"playlistVideoRenderer": video("p1")}]}});
        let (base, seen) = server(vec![first.to_string(), more.to_string(), videos.to_string()]);
        let c = Catalog::with_log(Config { base_url: base, helper: helper(&dir, 0), cookie: None }, Arc::new(|_: &str| {}));
        let tab = ChannelTab { kind: ChannelTabKind::Playlists, title: "x".into(), browse_id: "UCfake".into(), params: "P-playlists".into() };
        let p = c.channel_playlists(&tab).unwrap();
        let info = |id: &str| PlaylistInfo { id: id.into(), title: format!("title {id}"), count: Some(95), thumbnail: Some(format!("https://img.test/{id}.jpg")) };
        assert_eq!(p.lists, [info("PL1"), info("PL2")]);
        let q = c.more_playlists(p.next.as_ref().unwrap()).unwrap();
        assert_eq!((q.lists, q.next), (vec![info("PL3")], None));
        assert_eq!(ids(&c.channel_playlist("PL1").unwrap()), ["p1"]);
        let seen = seen.lock().unwrap();
        assert_eq!((seen[0].body["params"].as_str(), seen[1].body["continuation"].as_str(), seen[2].body["browseId"].as_str()), (Some("P-playlists"), Some("L2"), Some("VLPL1")));
    }

    /// REQ-YT-170 (a): the id of the channel in the cards of the 2 formats and in the watch answer.
    #[test]
    fn channel_ids_of_cards() {
        let mut v = video("a");
        assert_eq!(card(&v).unwrap().channel_id, None);
        v["channelThumbnailSupportedRenderers"] = json!({"channelThumbnailWithLinkRenderer": {"navigationEndpoint": channel_link("UCpic")}});
        assert_eq!(card(&v).unwrap().channel_id.as_deref(), Some("UCpic"));
        v["ownerText"]["runs"][0]["navigationEndpoint"] = channel_link("UCname");
        assert_eq!(card(&v).unwrap().channel_id.as_deref(), Some("UCname"));
        // Not a channel.
        v["ownerText"]["runs"][0]["navigationEndpoint"] = channel_link("FEwhat");
        assert_eq!(card(&v).unwrap().channel_id.as_deref(), Some("UCpic"));

        let tap = |id: &str| json!({"innertubeCommand": channel_link(id)});
        let meta = |m: Value| lockup_channel(&json!({"metadata": {"lockupMetadataViewModel": m}}));
        let name = json!({"contentMetadataViewModel": {"metadataRows": [{"metadataParts": [{"text": {"content": "x", "commandRuns": [{"onTap": tap("UCrun")}]}}]}]}});
        assert_eq!(meta(json!({"metadata": name})).as_deref(), Some("UCrun"));
        assert_eq!(meta(json!({"metadata": name, "image": {"decoratedAvatarViewModel": {"rendererContext": {"commandContext": {"onTap": tap("UCface")}}}}})).as_deref(), Some("UCface"));
        assert_eq!(meta(json!({})), None);

        let owner = json!({"videoSecondaryInfoRenderer": {"owner": {"videoOwnerRenderer": {"navigationEndpoint": channel_link("UCowner")}}}});
        assert_eq!(meta_of(&owner, "").channel_id.as_deref(), Some("UCowner"));
    }
}
