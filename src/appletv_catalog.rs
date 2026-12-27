//! Apple TV catalog for the browse window: the home (APPLETV-CATALOG, REQ-ATV-040, 004, 011), the
//! details, seasons and episodes, and what a title plays (APPLETV-DETAIL, REQ-ATV-041), the
//! search (APPLETV-SEARCH, REQ-ATV-042), and "continue watching" (APPLETV-CONTINUE, REQ-ATV-043).
//!
//! - Home: the page of the region (`/<region>`) for the common parameters, then
//!   `uts/v3/canvases/channels/tvs.sbd.4000` with them. Each shelf is a row, in the order of the
//!   service. The field paths are those of the real answer (`docs/qa/APPLETV-CATALOG.md` section 2):
//!   `data.canvas.shelves[]` with `header.title`, items with `id`, `title`, `type`, `images`.
//! - With a login: always the region of the account, never a default one. `me/account` says that
//!   the login expired: 1 background update (`appletv_login::refresh_once`), then `NotLoggedIn`,
//!   which the browse window shows as the expired login.
//! - Without a login (`guest_region`): the region of a pasted URL, else the one the user set in
//!   `services.json`, else the one the service's home page gives. No cookie and no token is sent.
//! - The rows stay in the memory of this process, no disk cache. When the login data comes or
//!   goes, they are dropped, and their row ids are stale (REQ-ATV-011 (d)). The answers of the
//!   titles go with them.
//! - Details: `uts/v3/movies/<id>` (with `ctx_agid` when the service gave one for this movie) and
//!   `uts/v3/shows/<id>`. Seasons and episodes: `uts/v3/shows/<id>/episodes` with
//!   `includeSeasonSummary`, then pages of 10 with `nextToken=<start>:10` up to
//!   `totalEpisodeCount`, as the web client asks for them (APPLETV-OBS10). The answers do not name
//!   a next page. The parameters are those of the home page. A title of another kind has only what the
//!   home or the search gave.
//! - Playback (`open_title`): the entry of `data.playables` of the movie or the episode, from the
//!   answer the details page has, as the web client does. `appletv_play::open_playable` plays it.
//! - HTTP 401 of a title request: the check of the login as for the home, then 1 more try.
//! - Search: `uts/v3/search` with the parameters of the home page, `searchTerm` and
//!   `topResultsOnly` (APPLETV-OBS9), 1 request for a term. The results are the items of
//!   all its shelves in 1 list. `uts/v3/search/hints` is not asked for: the browse window has no
//!   list of suggestions.
//!
//! - Continue watching (APPLETV-CONTINUE, REQ-ATV-043): with a login, the `upNextLockup` shelf of the
//!   home is read again from `uts/v3/shelves/uts.col.ChannelUpNext.tvs.sbd.4000` (`data.shelf`).
//!   It stays in its place as an Apple TV row, not in the merged row. `playable.playEvent` of an
//!   item has the position, the length and `isDone`; `playable` is also what the item plays.
//!   That position counts the main content only; a play starts at it (REQ-ATV-030).
//!
//! No token, cookie or URL query goes to the log or an error.
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use url::Url;

use crate::appletv_auth::{self, account_region, AuthError, Client};
use crate::appletv_login;
use crate::appletv_play::{self, choose, playables, Playable};
use crate::appletv_web::{agent, cookie_header, page_params, send, service_host, title_path, without_tokens, Answer, HeaderList, SetCookies, MAX_REDIRECTS, WEB};
use crate::browse::CONTINUE;
use crate::catalog::{CatalogError, Details, DetailsExtra, Episode, Home, Image, Kind, Page, Row, RowId, RowOutcome, Season, TitleRef};
use crate::disney_auth::Secret;
use crate::seek_index::redact_queries;
use crate::service::{Res, ServiceId, Source};
use crate::svcconfig::ServicesConfig;

const HOME: &str = "/api/uts/v3/canvases/channels/tvs.sbd.4000";
const TITLES: &str = "/api/uts/v3";
const SEARCH: &str = "/api/uts/v3/search";
const UP_NEXT: &str = "/api/uts/v3/shelves/uts.col.ChannelUpNext.tvs.sbd.4000";
/// `displayType` of the "continue watching" shelf.
const UP_NEXT_TYPE: &str = "upNextLockup";
/// The parameters that the web client adds to `UP_NEXT` (APPLETV-OBS4 section 4).
const UP_NEXT_PARAMS: [&str; 3] = ["ctx_brand", "ctx_cvs", "ctx_shelf"];
/// A play from the last seconds starts at 0 (REQ-ATV-043, as REQ-YT-160 (d)).
const END_S: u32 = 5;
/// `topResultsOnly` of a search: the web client always sends this value (APPLETV-OBS9).
const TOP_RESULTS_ONLY: &str = "true";
/// Episodes asked for in 1 page (`nextToken=<start>:<count>`), as the web client does.
const PAGE_EPISODES: u32 = 10;
/// Most pages read after the first answer of a show: 300 episodes.
const MAX_PAGES: u32 = 30;
/// `Row::context` of a row that is no special row of the browse window.
const CONTEXT: &str = "shelf";
/// Width asked for a picture (`{w}` of its address), as the pictures of the other services.
const IMAGE_W: u32 = 665;
const WIDE: f64 = 16.0 / 9.0;

type Refresh = Box<dyn Fn() -> anyhow::Result<Secret> + Send + Sync>;

/// What a page of the service gives for the API requests. No `Debug`: it has cookies.
#[derive(Clone)]
struct Session {
    params: Vec<(&'static str, String)>,
    /// `ctx_agid` of the movies that the service gave one for, by movie id.
    ctx_agid: HashMap<String, String>,
    /// The `Set-Cookie` lines of the page, for the playlists (`appletv_play`). Only in memory.
    set_cookie: SetCookies,
}

impl Session {
    /// The `sf` parameter: the region of the answers.
    fn region(&self) -> Option<&str> {
        self.params.iter().find(|(n, _)| *n == "sf").map(|(_, v)| v.as_str())
    }
}

/// The seasons and episodes of a show.
struct Show {
    seasons: Vec<Season>,
    episodes: Vec<Episode>,
}

/// The `episodes` answers of a show.
struct EpisodePages {
    /// The first answer, then the pages in their order. A page that failed is not here.
    answers: Vec<Value>,
    /// `totalEpisodeCount` of the first answer.
    total: Option<u32>,
    /// All requests, with the first one and a failed one.
    requests: u32,
    stopped: Stopped,
}

/// Why no more pages of a show were read.
enum Stopped {
    /// The first answer had all episodes.
    None,
    /// The first answer had no `totalEpisodeCount`.
    NoTotal,
    End,
    Empty,
    Limit,
    /// The request with this `nextToken` failed.
    Error(String),
}

/// What the service gave for the login of now.
#[derive(Default)]
struct State {
    generation: u64,
    /// Plus 1 each time the login or the region changes: an answer from before is not kept.
    epoch: u64,
    /// The state is that of a login.
    account: bool,
    rows: Vec<Row>,
    /// The results of the last search, by title id: their details pages need the card.
    found: HashMap<String, TitleRef>,
    /// The term asked for last. The late answer of an older one does not replace `found`.
    term: String,
    session: Option<Arc<Session>>,
    shows: HashMap<String, Arc<Show>>,
    /// The shows of which a page failed, for the details page that is open. The next one reads
    /// them again.
    partial: HashMap<String, Arc<Show>>,
    /// The `playables` entry of each movie and episode read, by title id.
    playables: HashMap<String, Value>,
    /// The kinds of the titles seen, and the show of each episode seen. They stay when the rest is
    /// dropped: a page that is open then can be read again.
    kinds: HashMap<String, Kind>,
    show_of: HashMap<String, String>,
}

impl State {
    /// Forget the answers. The row ids are stale after it.
    fn drop_all(&mut self) {
        self.generation += 1;
        self.epoch += 1;
        self.rows.clear();
        self.found.clear();
        self.term.clear();
        self.session = None;
        self.shows.clear();
        self.partial.clear();
        self.playables.clear();
    }
}

/// The Apple TV `Source`.
pub struct AppleCatalog {
    web: Url,
    client: Client,
    agent: ureq::Agent,
    /// The directory of the login data.
    dir: PathBuf,
    /// `services.json`.
    services: PathBuf,
    refresh: Refresh,
    /// Hosts that can get tokens and cookies at a playback.
    allowed: fn(&Url) -> bool,
    state: Mutex<State>,
}

impl AppleCatalog {
    /// No request and no file is read here.
    pub fn production() -> AppleCatalog {
        let web = Url::parse(WEB).expect("web address");
        AppleCatalog::new(web, Client::production(), appletv_login::login_dir(), crate::userenv::services_file(), Box::new(appletv_login::refresh_once))
    }

    fn new(web: Url, client: Client, dir: PathBuf, services: PathBuf, refresh: Refresh) -> AppleCatalog {
        AppleCatalog { web, client, agent: agent(Duration::from_secs(20)).build(), dir, services, refresh, allowed: service_host, state: Mutex::default() }
    }

    /// The login data file. The caller uses only its presence and its modification time.
    pub fn login_file(&self) -> PathBuf {
        self.dir.join("cookies.json")
    }

    /// The browse window has this service: there is login data, or the user set a region.
    pub fn wanted(&self) -> bool {
        self.login_file().exists() || self.set_region().is_some()
    }

    /// The login changed: forget the answers.
    pub fn reload(&self) {
        self.lock().drop_all();
    }

    fn set_region(&self) -> Option<String> {
        ServicesConfig::load(&self.services).ok()?.region(ServiceId::AppleTv)
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The state, without the answers of the time before a login or a logout.
    fn current(&self) -> MutexGuard<'_, State> {
        let account = appletv_login::load(&self.dir).is_some();
        let mut st = self.lock();
        if st.account != account {
            st.drop_all();
            st.account = account;
        }
        st
    }

    /// The headers of an API request: tokens and cookie of the login, else general headers only
    /// (APPLETV-OBS1 section 4).
    fn api_headers(&self) -> Res<HeaderList> {
        let Some(c) = appletv_login::load(&self.dir) else {
            let mut general = appletv_auth::browser_headers();
            general.push(("referer", format!("{WEB}/")));
            return Ok(general);
        };
        let mut api = self.client.headers(&c.user_token()).map_err(auth_error)?.media();
        // The same site: a cookie and no `origin` (APPLETV-OBS7 section 2.1).
        api.push(("cookie", cookie_header(&c, appletv_login::COOKIE_NAMES)));
        Ok(api)
    }

    /// The region of the account; None without a login. Expired: 1 background update, which writes
    /// new login data.
    fn account(&self) -> Res<Option<String>> {
        let Some(c) = appletv_login::load(&self.dir) else { return Ok(None) };
        let region = account_region(&self.client, &c.user_token(), &mut || (self.refresh)()).map_err(auth_error)?;
        Ok(Some(region.storefront))
    }

    /// The home page of the region (None: the one the service gives) for the API parameters.
    fn open_session(&self) -> Res<Session> {
        // No page of the browse window takes a URL yet.
        let region = self.account()?.or_else(|| guest_region(None, self.set_region()));
        let (html, set_cookie) = self.page(region.as_deref(), &without_tokens(self.api_headers()?))?;
        let params = page_params(&html).map_err(|e| {
            eprintln!("[appletv] home: {e:#}");
            CatalogError::Parse("home page: parameters".into())
        })?;
        Ok(Session { params, ctx_agid: ctx_agids(&html), set_cookie })
    }

    /// The session of the last home, else a new one; and the epoch it is of.
    fn session(&self) -> Res<(u64, Arc<Session>)> {
        let epoch = {
            let st = self.current();
            if let Some(s) = &st.session {
                return Ok((st.epoch, s.clone()));
            }
            st.epoch
        };
        let s = Arc::new(self.open_session()?);
        let mut st = self.current();
        if st.epoch == epoch {
            st.session = Some(s.clone());
        }
        Ok((epoch, s))
    }

    /// 1 API request with the parameters of `s` and `more`. `what` names it in the errors.
    fn api(&self, s: &Session, path: &str, more: &[(&str, &str)], what: &str) -> Res<Value> {
        let mut url = self.web.join(path).map_err(|_| CatalogError::Parse(format!("{what}: address")))?;
        url.query_pairs_mut().extend_pairs(&s.params).extend_pairs(more);
        let mut a = self.get(&url, &self.api_headers()?, what)?;
        // `me/account` says whether the login expired (REQ-ATV-004).
        if a.status == 401 && self.account()?.is_some() {
            a = self.get(&url, &self.api_headers()?, what)?;
        }
        if a.status != 200 {
            return Err(CatalogError::Api(format!("{what}: HTTP {}", a.status)));
        }
        serde_json::from_slice(&a.body).map_err(|_| CatalogError::Parse(format!("{what}: not JSON")))
    }

    /// The answer for movie `id`. Its `playables` entry is kept.
    fn movie(&self, id: &str) -> Res<Value> {
        let (epoch, s) = self.session()?;
        let agid = s.ctx_agid.get(id).map(|v| ("ctx_agid", v.as_str()));
        let v = self.api(&s, &format!("{TITLES}/movies/{id}"), agid.as_slice(), "movie")?;
        let mut own = playables(v.pointer("/data/playables"));
        own.retain(|(_, p)| !of_another(p, id, id));
        let entry = choose(&own).cloned();
        eprintln!("[appletv] movie playable={} ctx_agid={}", u8::from(entry.is_some()), u8::from(agid.is_some()));
        let mut st = self.current();
        if let Some(p) = entry.filter(|_| st.epoch == epoch) {
            st.playables.insert(id.to_string(), p);
        }
        Ok(v)
    }

    /// The `episodes` answers of show `id`, 1 request after the other. An expired login is
    /// always an error, another failure only that of the first one: after it, what was read counts.
    fn episode_pages(&self, s: &Session, id: &str) -> Res<EpisodePages> {
        let path = format!("{TITLES}/shows/{id}/episodes");
        let first = self.api(s, &path, &[("includeSeasonSummary", "true")], "episodes")?;
        let count = episode_list(&first)?.len();
        eprintln!("{}", keys_log(&first));
        let total = number(&first["data"], "totalEpisodeCount");
        let mut pages = EpisodePages { answers: vec![first], total, requests: 1, stopped: Stopped::None };
        let Some(total) = total else {
            pages.stopped = Stopped::NoTotal;
            return Ok(pages);
        };
        if count >= total as usize {
            return Ok(pages);
        }
        let mut start = 0;
        // A page with only known episodes does not end it: the first answer can be from the middle.
        pages.stopped = loop {
            if start >= total {
                break Stopped::End;
            }
            if start >= MAX_PAGES * PAGE_EPISODES {
                break Stopped::Limit;
            }
            let token = format!("{start}:{PAGE_EPISODES}");
            let more = [("nextToken", token.as_str()), ("selectedSeasonEpisodesOnly", "false"), ("includeSeasonSummary", "false")];
            pages.requests += 1;
            let answer = self.api(s, &path, &more, "episodes").and_then(|v| Ok((episode_list(&v)?.is_empty(), v)));
            match answer {
                Ok((true, _)) => break Stopped::Empty,
                Ok((false, v)) => pages.answers.push(v),
                Err(e @ CatalogError::NotLoggedIn(_)) => return Err(e),
                Err(e) => {
                    eprintln!("[appletv] {e}");
                    break Stopped::Error(token);
                }
            }
            start += PAGE_EPISODES;
        };
        Ok(pages)
    }

    /// The seasons and episodes of show `id`, from the service. They and the `playables` entries
    /// are kept.
    fn show(&self, id: &str) -> Res<Arc<Show>> {
        let (epoch, s) = self.session()?;
        let pages = self.episode_pages(&s, id)?;
        let (show, found) = show(id, &pages.answers)?;
        eprintln!("{}", show_log(&show, found.len(), &pages));
        let show = Arc::new(show);
        let mut st = self.current();
        st.show_of.extend(show.episodes.iter().map(|e| (e.id.clone(), id.to_string())));
        if st.epoch == epoch {
            st.playables.extend(found);
            st.partial.remove(id);
            let failed = matches!(pages.stopped, Stopped::Error(_));
            let known = if failed { &mut st.partial } else { &mut st.shows };
            known.insert(id.to_string(), show.clone());
        }
        Ok(show)
    }

    /// The `playables` entry of movie or episode `id`: the one read before, else from the service.
    fn playable(&self, id: &str) -> Res<Option<Value>> {
        let (known, show, kind) = {
            let st = self.current();
            (st.playables.get(id).cloned(), st.show_of.get(id).cloned(), st.kinds.get(id).copied())
        };
        if known.is_some() {
            return Ok(known);
        }
        match (show, kind) {
            (Some(show), _) => drop(self.show(&show)?),
            (None, Some(Kind::Movie)) => drop(self.movie(id)?),
            _ => {}
        }
        Ok(self.current().playables.get(id).cloned())
    }

    /// Open movie or episode `id` for playback (REQ-ATV-041). The error text is for the user; an
    /// expired login is `CatalogError::NotLoggedIn`.
    pub fn open_title(&self, id: &str) -> anyhow::Result<appletv_play::Opened> {
        let expired = || CatalogError::NotLoggedIn(ServiceId::AppleTv.name());
        if appletv_login::load(&self.dir).is_none() {
            return Err(expired().into());
        }
        let data = self.playable(id).and_then(|p| Ok((p, self.session()?.1)));
        let (entry, session) = data.map_err(|e| match e {
            CatalogError::NotLoggedIn(_) => e.into(),
            e => {
                eprintln!("[appletv] play: {e}");
                anyhow::anyhow!("無法開始播放。請檢查網路後重新播放。")
            }
        })?;
        let entry = entry.ok_or_else(|| anyhow::anyhow!("這部影片沒有可以播放的內容"))?;
        let p = Playable { id, entry: &entry, set_cookie: &session.set_cookie, params: &session.params };
        appletv_play::open_playable(&self.client, &self.dir, &p, self.allowed, &mut || (self.refresh)()).map_err(|e| match e.downcast_ref() {
            Some(AuthError::LoginExpired) => expired().into(),
            _ => e,
        })
    }

    /// The HTML of the home page, and its `Set-Cookie` lines. A redirect is followed only on the same site and, with a
    /// `region`, only in that region: `sf` must be of the same region (REQ-ATV-010).
    fn page(&self, region: Option<&str>, headers: &HeaderList) -> Res<(String, SetCookies)> {
        let mut url = self.web.join(region.unwrap_or("")).map_err(|_| CatalogError::Parse("region".into()))?;
        let mut set_cookie = Vec::new();
        for _ in 0..=MAX_REDIRECTS {
            let a = self.get(&url, headers, "home page")?;
            set_cookie.push((url.clone(), a.set_cookie));
            match a.status {
                200 => {
                    eprintln!("[appletv] home region={}", first_part(&url).unwrap_or_else(|| "-".into()));
                    return Ok((String::from_utf8_lossy(&a.body).into_owned(), set_cookie));
                }
                300..=399 => {
                    let next = a.location.and_then(|l| url.join(&l).ok()).filter(|n| n.origin() == self.web.origin());
                    let next = next.ok_or_else(|| CatalogError::Api("home page: redirect to another site".into()))?;
                    if region.is_some() && first_part(&next).as_deref() != region {
                        return Err(CatalogError::Api("home page: redirect to another region".into()));
                    }
                    url = next;
                }
                s => return Err(CatalogError::Api(format!("home page: HTTP {s}"))),
            }
        }
        Err(CatalogError::Api("home page: too many redirects".into()))
    }

    fn get(&self, url: &Url, headers: &HeaderList, what: &str) -> Res<Answer> {
        send(&self.agent, url, headers, None).map_err(|e| {
            eprintln!("[appletv] {what}: {}", redact_queries(&format!("{e:#}")));
            CatalogError::Network
        })
    }

    /// Puts the items of `UP_NEXT` in the "continue watching" shelf of the `home` answer. No such
    /// shelf: no request. A failed request: the items of the home stay; an expired login is an error.
    fn read_up_next(&self, s: &Session, home: &mut Value) -> Res<()> {
        let list = home.pointer_mut("/data/canvas/shelves").and_then(Value::as_array_mut);
        let Some(shelf) = list.and_then(|l| l.iter_mut().find(|s| is_up_next(s))) else { return Ok(()) };
        // Only values that the service gave with the shelf: where the web client has them from was
        // not observed.
        let url = text(shelf, "url").and_then(|u| self.web.join(&u).ok());
        let more: Vec<(String, String)> = url.iter().flat_map(|u| u.query_pairs().into_owned()).filter(|(n, _)| UP_NEXT_PARAMS.contains(&n.as_str())).collect();
        let pairs: Vec<(&str, &str)> = more.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
        let items = self.api(s, UP_NEXT, &pairs, "up next").and_then(|mut v| match v.pointer_mut("/data/shelf/items").map(Value::take) {
            Some(Value::Array(items)) => Ok(items),
            _ => Err(CatalogError::Parse("up next: data.shelf.items".into())),
        });
        match items {
            Ok(items) => {
                eprintln!("[appletv] up next items={} ctx={}", items.len(), pairs.len());
                shelf["items"] = Value::Array(items);
            }
            Err(e @ CatalogError::NotLoggedIn(_)) => return Err(e),
            Err(e) => eprintln!("[appletv] {e}"),
        }
        Ok(())
    }

    /// The title `id` as the home or a search has it. The "continue watching" row comes first: it
    /// has the position.
    fn title(&self, id: &str) -> Option<TitleRef> {
        let st = self.current();
        let (first, others): (Vec<&Row>, Vec<&Row>) = st.rows.iter().partition(|r| r.context == CONTINUE);
        first.into_iter().chain(others).flat_map(|r| &r.items).find(|t| t.id == id).or_else(|| st.found.get(id)).cloned()
    }
}

fn auth_error(e: AuthError) -> CatalogError {
    match e {
        AuthError::LoginExpired => CatalogError::NotLoggedIn(ServiceId::AppleTv.name()),
        e => CatalogError::Api(e.to_string()),
    }
}

/// The region without a login (REQ-ATV-011 (c)): that of the `pasted` title URL, else the one the
/// user `set`. None: the service's home page gives it.
fn guest_region(pasted: Option<&Url>, set: Option<String>) -> Option<String> {
    let url = pasted.and_then(title_path).map(|(r, ..)| r.to_ascii_lowercase());
    url.or(set)
}

/// The first part of the path when it is a region (2 letters), in lower case.
fn first_part(url: &Url) -> Option<String> {
    let p = url.path_segments()?.next()?;
    (p.len() == 2 && p.bytes().all(|b| b.is_ascii_alphabetic())).then(|| p.to_ascii_lowercase())
}

/// `ctx_agid` of the movie links in `text` (`umc.cmc.<id>?...ctx_agid=<value>`), by movie id.
fn ctx_agids(text: &str) -> HashMap<String, String> {
    let alnum = |s: &str| s.bytes().take_while(u8::is_ascii_alphanumeric).count();
    let one = |(at, prefix): (usize, &str)| {
        let tail = &text[at + prefix.len()..];
        let (id, rest) = tail.split_at(alnum(tail));
        let query = rest.strip_prefix('?')?.split(['"', '\'', '<', '>', ' ', '#']).next()?;
        let (_, v) = query.split_once("ctx_agid=")?;
        let v = &v[..alnum(v)];
        (!v.is_empty()).then(|| (format!("{prefix}{id}"), v.to_string()))
    };
    text.match_indices("umc.cmc.").filter_map(one).collect()
}

// ---------------------------------------------------------------- the answers

/// The shelves of a home or search answer. `what` names it in the error.
fn shelves<'a>(answer: &'a Value, what: &str) -> Res<&'a Vec<Value>> {
    let list = answer.pointer("/data/canvas/shelves").and_then(Value::as_array);
    list.ok_or_else(|| CatalogError::Parse(format!("{what}: data.canvas.shelves")))
}

/// The results of a search answer, in its order: the items of all shelves, each title once. An
/// item that is no title (a person, a channel) has no details page and is left out.
fn results(answer: &Value) -> Res<Vec<TitleRef>> {
    let items = shelves(answer, "search")?.iter().filter_map(|s| s.get("items")?.as_array()).flatten();
    let mut seen = HashSet::new();
    Ok(items.filter_map(title).filter(|t| t.kind != Kind::Unknown && seen.insert(t.id.clone())).collect())
}

/// The "continue watching" shelf.
fn is_up_next(shelf: &Value) -> bool {
    shelf.get("displayType").and_then(Value::as_str) == Some(UP_NEXT_TYPE)
}

/// A card of the "continue watching" shelf: `title` with its length, and its position when it is
/// not watched to the end.
fn up_next_title(v: &Value) -> Option<TitleRef> {
    let mut t = title(v)?;
    if let Some(e) = v.pointer("/playable/playEvent") {
        t.runtime_s = number(e, "contentMediaLengthInSeconds");
        t.bookmark_s = number(e, "contentPlayCursorInSeconds").filter(|_| e["isDone"] != Value::Bool(true));
    }
    Some(t)
}

/// The `playable` of each movie and episode of the "continue watching" shelf, by title id. A show
/// plays from its episodes. Never an entry that names another title.
fn up_next_playables(home: &Value) -> HashMap<String, Value> {
    let shelves = home.pointer("/data/canvas/shelves").and_then(Value::as_array).into_iter().flatten();
    let items = shelves.filter(|s| is_up_next(s)).filter_map(|s| s["items"].as_array()).flatten();
    let one = |v: &Value| {
        let t = title(v).filter(|t| matches!(t.kind, Kind::Movie | Kind::Episode))?;
        let show = text(v, "showId").filter(|_| t.kind == Kind::Episode);
        let own = |p: &&Value| !of_another(p, show.as_deref().unwrap_or(&t.id), &t.id);
        let p = v.get("playable").filter(|p| p.pointer("/assets/hlsUrl").is_some_and(Value::is_string)).filter(own)?;
        Some((t.id, p.clone()))
    };
    items.filter_map(one).collect()
}

/// Where a play starts (REQ-ATV-043): at the position, but at 0 in the last `END_S` seconds.
pub fn start_s(bookmark_s: Option<u32>, runtime_s: Option<u32>) -> u32 {
    let at = bookmark_s.unwrap_or(0);
    if runtime_s.is_some_and(|r| at.saturating_add(END_S) >= r) { 0 } else { at }
}

/// The rows of a home answer, in its order. The name of a row is `header.title`, else the `title`
/// of the shelf, else empty. A shelf without a card to show is left out; `rank` is the place in
/// the answer.
fn rows(answer: &Value, generation: u64) -> Res<Vec<Row>> {
    let shelves = shelves(answer, "home")?;
    let row = |(rank, s): (usize, &Value)| {
        let (context, card): (_, fn(&Value) -> Option<TitleRef>) = if is_up_next(s) { (CONTINUE, up_next_title) } else { (CONTEXT, title) };
        let items: Vec<TitleRef> = s.get("items")?.as_array()?.iter().filter_map(card).collect();
        let list_id = text(s, "id").unwrap_or_else(|| format!("shelf-{rank}"));
        let name = s.get("header").and_then(|h| text(h, "title")).or_else(|| text(s, "title")).unwrap_or_default();
        (!items.is_empty()).then(|| Row { rank, id: RowId { generation, list_id }, context: context.into(), name, length: items.len(), items })
    };
    Ok(shelves.iter().enumerate().filter_map(row).collect())
}

fn text(v: &Value, name: &str) -> Option<String> {
    v.get(name)?.as_str().filter(|s| !s.is_empty()).map(str::to_string)
}

fn title(v: &Value) -> Option<TitleRef> {
    let kind = match v.get("type").and_then(Value::as_str) {
        Some("Movie") => Kind::Movie,
        Some("Show") => Kind::Show,
        Some("Season") => Kind::Season,
        Some("Episode") => Kind::Episode,
        _ => Kind::Unknown,
    };
    Some(TitleRef { id: text(v, "id")?, kind, title: text(v, "title")?, poster: v.get("images").and_then(poster), runtime_s: None, bookmark_s: None, logo: None })
}

/// The picture of a card from `images` (an object of `{url, width, height}` by name): the one whose
/// form is nearest to 16:9, the form of the cards.
/// Never `contentLogo`: it is the title as a logo, not a picture (REQ-ATV-040).
fn poster(images: &Value) -> Option<Image> {
    let size = |v: &Value, n: &str| v.get(n).and_then(Value::as_f64).filter(|x| *x > 0.0);
    let one = |v: &Value| {
        let form = size(v, "width").zip(size(v, "height")).map_or(WIDE, |(w, h)| w / h);
        // Steps of 0.01: nearly the same form counts as the same.
        let off = ((form - WIDE).abs() * 100.0).round() as u64;
        Some((off, form, text(v, "url")?))
    };
    let (_, form, url) = images.as_object()?.iter().filter(|(name, _)| *name != "contentLogo").filter_map(|(_, v)| one(v)).min_by_key(|(off, ..)| *off)?;
    let (width, height) = (IMAGE_W, (f64::from(IMAGE_W) / form).round() as u32);
    // The address can be a template: size, crop code (none) and format.
    let url = url.replace("{w}", &width.to_string()).replace("{h}", &height.to_string()).replace("{c}", "").replace("{f}", "jpg");
    Some(Image { url, width, height })
}

/// The details of title `id` from `content` of its answer; `card`: the title as the home or a search has it.
fn title_details(id: &str, kind: Kind, content: &Value, card: Option<TitleRef>) -> Res<Details> {
    let (name, picture, bookmark_s, runtime_s) = card.map_or((None, None, None, None), |t| (Some(t.title), t.poster, t.bookmark_s, t.runtime_s));
    let names = |n: &str| -> Vec<String> { content.get(n).and_then(Value::as_array).map_or(Vec::new(), |a| a.iter().filter_map(|g| text(g, "name")).collect()) };
    Ok(Details {
        id: id.to_string(),
        kind,
        title: text(content, "title").or(name).ok_or_else(|| CatalogError::Parse("details: title".into()))?,
        synopsis: text(content, "description").unwrap_or_default(),
        year: content.get("releaseDate").and_then(year),
        maturity: content.get("rating").and_then(|r| text(r, "displayName")),
        // The length that the position is of comes first.
        runtime_s: runtime_s.or(number(content, "duration").filter(|_| kind == Kind::Movie)),
        season_count: None,
        episode_count: None,
        bookmark_s,
        credits_offset_s: None,
        intro_s: None,
        recap_s: None,
        request_id: None,
        track_id: None,
        backdrop: content.get("images").and_then(poster).or(picture),
        current_episode: None,
        extra: Box::new(DetailsExtra { genres: names("genres"), ..DetailsExtra::default() }),
    })
}

/// A whole number above 0.
fn number(v: &Value, name: &str) -> Option<u32> {
    v.get(name)?.as_u64().and_then(|n| u32::try_from(n).ok()).filter(|n| *n > 0)
}

/// The `seasonNumber` of an episode or a season summary: 0 is the season of the specials.
fn season_number(v: &Value) -> Option<u32> {
    v.get("seasonNumber")?.as_u64().and_then(|n| u32::try_from(n).ok())
}

/// The year of a date: Unix milliseconds, or a text that starts with the year.
fn year(date: &Value) -> Option<u16> {
    let iso = date.as_u64().map(crate::disney_play::iso_time);
    iso.as_deref().or(date.as_str())?.get(..4)?.parse().ok()
}

/// The episodes of an `episodes` answer.
fn episode_list(answer: &Value) -> Res<&Vec<Value>> {
    answer["data"]["episodes"].as_array().ok_or_else(|| CatalogError::Parse("episodes: data.episodes".into()))
}

/// The log line of the field names of the first `episodes` answer. No values.
fn keys_log(answer: &Value) -> String {
    let keys: Vec<&str> = answer["data"].as_object().into_iter().flatten().map(|(k, _)| k.as_str()).collect();
    format!("[appletv] episodes data keys={}", keys.join(","))
}

/// The log line of a show that was read.
fn show_log(show: &Show, playable: usize, pages: &EpisodePages) -> String {
    let total = pages.total.map_or("-".into(), |n| n.to_string());
    let stopped = match &pages.stopped {
        Stopped::None => "none".into(),
        Stopped::NoTotal => "no_total".into(),
        Stopped::End => "end".into(),
        Stopped::Empty => "empty".into(),
        Stopped::Limit => "limit".into(),
        Stopped::Error(token) => format!("error nextToken={token}"),
    };
    format!("[appletv] show seasons={} episodes={}/{total} playable={playable} pages={} stopped={stopped}", show.seasons.len(), show.episodes.len(), pages.requests)
}

/// The seasons and episodes of the `episodes` answers for show `id`, and the `playables` entry of
/// each episode that has one. The seasons are those of the summary, which only the first answer
/// has, and those of the episodes. Each episode is there once, in the order of the numbers.
fn show(id: &str, answers: &[Value]) -> Res<(Show, HashMap<String, Value>)> {
    let (mut episodes, mut found) = (Vec::new(), HashMap::new());
    let mut seen = HashSet::new();
    let mut listed: BTreeMap<u32, u32> = BTreeMap::new();
    let mut list = Vec::new();
    for a in answers {
        let all = playables(a["data"].get("playables"));
        for e in episode_list(a)? {
            let Some(ep) = text(e, "id") else { continue };
            // Also of an episode that is known: its first answer can be without the entry.
            if let Some(p) = episode_playable(&all, id, &ep, e) {
                found.entry(ep.clone()).or_insert_with(|| p.clone());
            }
            list.push((ep, e));
        }
    }
    for (ep, e) in list {
        let Some(title) = text(e, "title") else { continue };
        if !seen.insert(ep.clone()) {
            continue;
        }
        let season = season_number(e).unwrap_or(1);
        let count = listed.entry(season).or_default();
        *count += 1;
        episodes.push(Episode {
            id: ep,
            season,
            number: number(e, "episodeNumber").unwrap_or(*count),
            title,
            runtime_s: number(e, "duration"),
            bookmark_s: None,
            credits_offset_s: None,
            intro_s: None,
            recap_s: None,
            still: e.get("images").and_then(poster),
            synopsis: text(e, "description"),
            unreleased: false,
            avail_text: None,
        });
    }
    episodes.sort_by_key(|e| (e.season, e.number));
    let season = |number: u32, short_name: String, episode_count: u32| (number, Season { id: format!("{id}/{number}"), number, short_name, episode_count });
    let mut seasons: BTreeMap<u32, Season> = listed.iter().map(|(n, count)| season(*n, String::new(), *count)).collect();
    for s in answers[0]["data"]["seasonSummaries"].as_array().into_iter().flatten() {
        let Some(n) = season_number(s) else { continue };
        let count = number(s, "episodeCount").or(listed.get(&n).copied()).unwrap_or(0);
        seasons.extend([season(n, text(s, "title").or(text(s, "label")).unwrap_or_default(), count)]);
    }
    // The specials come last: the details page opens at the first season.
    let specials = seasons.remove(&0);
    Ok((Show { seasons: seasons.into_values().chain(specials).collect(), episodes }, found))
}

/// The `playables` entry of episode `id`: one in the episode `e` itself, one that `e` names by its
/// key, or one that names the episode. Never one that names another title.
fn episode_playable<'a>(all: &[(&'a str, &'a Value)], show: &str, id: &str, e: &'a Value) -> Option<&'a Value> {
    let mut own = playables(e.get("playables"));
    own.extend(all.iter().filter(|(k, p)| (!k.is_empty() && mentions(e, k)) || titles(p).any(|t| t == id)));
    own.retain(|(_, p)| !of_another(p, show, id));
    choose(&own)
}

/// The titles (`umc.cmc.<id>`) that a `playables` entry names, in its own fields or as `content.id`.
fn titles(p: &Value) -> impl Iterator<Item = &str> {
    let own = p.as_object().into_iter().flat_map(|o| o.values());
    own.chain(p.pointer("/content/id")).filter_map(Value::as_str).filter(|s| s.starts_with("umc.cmc."))
}

/// A `playables` entry names other titles and not `id`. The `show` of an episode is no other title.
fn of_another(p: &Value, show: &str, id: &str) -> bool {
    titles(p).any(|t| t != show && t != id) && !titles(p).any(|t| t == id)
}

/// `s` is a text or a field name somewhere in `v`.
fn mentions(v: &Value, s: &str) -> bool {
    match v {
        Value::String(t) => t == s,
        Value::Array(a) => a.iter().any(|v| mentions(v, s)),
        Value::Object(o) => o.iter().any(|(k, v)| k == s || mentions(v, s)),
        _ => false,
    }
}

// ---------------------------------------------------------------- Source

impl Source for AppleCatalog {
    fn home(&self, _rows: usize, _per_row: usize) -> Res<Home> {
        let mut again = true;
        loop {
            let (account, epoch) = {
                let st = self.current();
                (st.account, st.epoch)
            };
            let answer = self.open_session().and_then(|s| {
                let mut v = self.api(&s, HOME, &[], "home")?;
                if account {
                    self.read_up_next(&s, &mut v)?;
                }
                Ok((s, v))
            });
            // A login or a logout during the requests: the answer is not of this user.
            let changed = appletv_login::load(&self.dir).is_some() != account;
            if changed && std::mem::replace(&mut again, false) {
                continue;
            }
            let (mut session, answer) = answer?;
            if account {
                crate::login_lastok::record(ServiceId::AppleTv);
            }
            session.ctx_agid.extend(ctx_agids(&answer.to_string()));
            let mut st = self.lock();
            // A home of the same login and region replaces the rows only: the rest is still of use.
            // `changed`: the retry was used up, and `st.account` can be that of before the change.
            let same = !changed && st.epoch == epoch && st.account == account && st.session.as_ref().is_some_and(|old| old.region() == session.region());
            if same {
                st.generation += 1;
                st.rows.clear();
            } else {
                st.drop_all();
            }
            st.account = account;
            st.session = Some(Arc::new(session));
            st.rows = rows(&answer, st.generation)?;
            st.playables.extend(up_next_playables(&answer));
            let kinds: Vec<_> = st.rows.iter().flat_map(|r| &r.items).map(|t| (t.id.clone(), t.kind)).collect();
            st.kinds.extend(kinds);
            eprintln!("[appletv] home login={} rows={}", u8::from(account), st.rows.len());
            return Ok(Home { generation: st.generation, rows: st.rows.clone(), billboard: None });
        }
    }

    /// The home has every card of a row: no request.
    fn row_op(&self, old: &Row, from: u32, _rows: usize, _per_row: usize) -> Res<RowOutcome> {
        let st = self.current();
        let row = st.rows.iter().find(|r| r.id == old.id).ok_or(CatalogError::StaleRow)?;
        Ok(RowOutcome::Page(Page { items: row.items.iter().skip(from as usize).cloned().collect(), next: None }))
    }

    fn details(&self, id: &str) -> Res<Details> {
        let card = self.title(id);
        let kind = self.lock().kinds.get(id).copied();
        let answer = match kind {
            Some(Kind::Movie) => self.movie(id)?,
            Some(Kind::Show) => self.api(&self.session()?.1, &format!("{TITLES}/shows/{id}"), &[], "show")?,
            // Only what the home or the search gave.
            _ => {
                let card = card.ok_or_else(|| CatalogError::Api("details: the title is not in the home or a search".into()))?;
                return title_details(id, card.kind, &Value::Null, Some(card));
            }
        };
        let content = answer.pointer("/data/content").ok_or_else(|| CatalogError::Parse("details: data.content".into()))?;
        title_details(id, kind.unwrap_or(Kind::Unknown), content, card)
    }

    /// A details page opens with it: a show of which a page failed is read again.
    fn seasons(&self, show_id: &str) -> Res<Vec<Season>> {
        let known = self.current().shows.get(show_id).cloned();
        Ok(known.map_or_else(|| self.show(show_id), Ok)?.seasons.clone())
    }

    /// All episodes of the season (`<show id>/<number>`), from the answers of `seasons`.
    fn episodes(&self, season_id: &str, from: u32) -> Res<Page<Episode>> {
        let parsed = season_id.rsplit_once('/').and_then(|(show, n)| Some((show, n.parse::<u32>().ok()?)));
        let (show_id, number) = parsed.ok_or_else(|| CatalogError::Api("episodes: season id".into()))?;
        let known = {
            let st = self.current();
            st.shows.get(show_id).or_else(|| st.partial.get(show_id)).cloned()
        };
        let show = known.map_or_else(|| self.show(show_id), Ok)?;
        let items: Vec<Episode> = show.episodes.iter().filter(|e| e.season == number).skip(from as usize).cloned().collect();
        // Not an empty list: the page would say that the season has no episode.
        if items.is_empty() && from == 0 {
            return Err(CatalogError::Api("episodes: the answer has none of this season".into()));
        }
        Ok(Page { items, next: None })
    }

    /// The titles found for `term`, all in 1 page (`next` is None).
    fn search(&self, term: &str, from: u32) -> Res<Page<TitleRef>> {
        let term = term.trim();
        if term.is_empty() || from != 0 {
            return Ok(Page { items: Vec::new(), next: None });
        }
        let (epoch, s) = self.session()?;
        {
            let mut st = self.current();
            // Else the login changed: this is not the last term of the new state.
            if st.epoch == epoch {
                st.term = term.to_string();
            }
        }
        let answer = self.api(&s, SEARCH, &[("searchTerm", term), ("topResultsOnly", TOP_RESULTS_ONLY)], "search")?;
        drop(s);
        let items = results(&answer)?;
        eprintln!("[appletv] search shelves={} results={}", shelves(&answer, "search")?.len(), items.len());
        let mut st = self.current();
        let own_epoch = st.epoch == epoch;
        st.kinds.extend(items.iter().map(|t| (t.id.clone(), t.kind)));
        if own_epoch && st.term == term {
            st.found = items.iter().map(|t| (t.id.clone(), t.clone())).collect();
        }
        // The movie links of the answer, as those of the home.
        if let Some(own) = st.session.as_mut().filter(|_| own_epoch) {
            Arc::make_mut(own).ctx_agid.extend(ctx_agids(&answer.to_string()));
        }
        Ok(Page { items, next: None })
    }

    /// The row of the last home: no request.
    fn continue_watching(&self) -> Res<Option<Row>> {
        Ok(self.current().rows.iter().find(|r| r.context == CONTINUE).cloned())
    }
}

#[cfg(test)]
mod tests;
