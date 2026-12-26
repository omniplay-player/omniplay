//! Apple TV catalog for the browse window: the home (APPLETV-CATALOG, REQ-ATV-040, 004, 011).
//!
//! - Home: the page of the region (`/<region>`) for the common parameters, then
//!   `uts/v3/canvases/channels/tvs.sbd.4000` with them. Each shelf is a row, in the order of the
//!   service. The field paths follow the search answer of APPLETV-OBS4 section 4
//!   (`data.canvas.shelves[]`, items with `id`, `title`, `type`); shelf titles and pictures are
//!   not observed yet, qa checks them.
//! - With a login: always the region of the account, never a default one. `me/account` says that
//!   the login expired: 1 background update (`appletv_login::refresh_once`), then `NotLoggedIn`,
//!   which the browse window shows as the expired login.
//! - Without a login (`guest_region`): the region of a pasted URL, else the one the user set in
//!   `services.json`, else the one the service's home page gives. No cookie and no token is sent.
//! - The rows stay in the memory of this process, no disk cache. When the login data comes or
//!   goes, they are dropped, and their row ids are stale (REQ-ATV-011 (d)).
//! - Details have only what the home gave (APPLETV-DETAIL adds the rest). No search yet.
//!
//! No token, cookie or URL query goes to the log or an error.
use serde_json::Value;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;
use url::Url;

use crate::appletv_auth::{self, account_region, AuthError, Client};
use crate::appletv_login::{self, Cookies};
use crate::appletv_web::{agent, cookie_header, page_params, send, title_path, without_tokens, Answer, HeaderList, MAX_REDIRECTS, WEB};
use crate::catalog::{CatalogError, Details, DetailsExtra, Episode, Home, Image, Kind, Page, Row, RowId, RowOutcome, Season, TitleRef};
use crate::disney_auth::Secret;
use crate::seek_index::redact_queries;
use crate::service::{Res, ServiceId, Source};
use crate::svcconfig::ServicesConfig;

const HOME: &str = "/api/uts/v3/canvases/channels/tvs.sbd.4000";
/// `Row::context` of every row: no special row of the browse window.
const CONTEXT: &str = "shelf";
/// Width asked for a picture (`{w}` of its address), as the pictures of the other services.
const IMAGE_W: u32 = 665;
const WIDE: f64 = 16.0 / 9.0;

type Refresh = Box<dyn Fn() -> anyhow::Result<Secret> + Send + Sync>;

/// What the last home gave.
#[derive(Default)]
struct State {
    generation: u64,
    /// The rows are those of a login.
    account: bool,
    rows: Vec<Row>,
}

impl State {
    /// Forget the rows. Their ids are stale after it.
    fn drop_rows(&mut self) {
        self.generation += 1;
        self.rows.clear();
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
    state: Mutex<State>,
}

impl AppleCatalog {
    /// No request and no file is read here.
    pub fn production() -> AppleCatalog {
        let web = Url::parse(WEB).expect("web address");
        AppleCatalog::new(web, Client::production(), appletv_login::login_dir(), crate::userenv::services_file(), Box::new(appletv_login::refresh_once))
    }

    fn new(web: Url, client: Client, dir: PathBuf, services: PathBuf, refresh: Refresh) -> AppleCatalog {
        AppleCatalog { web, client, agent: agent(Duration::from_secs(20)).build(), dir, services, refresh, state: Mutex::default() }
    }

    /// The login data file. The caller uses only its presence and its modification time.
    pub fn login_file(&self) -> PathBuf {
        self.dir.join("cookies.json")
    }

    /// The browse window has this service: there is login data, or the user set a region.
    pub fn wanted(&self) -> bool {
        self.login_file().exists() || self.set_region().is_some()
    }

    /// The login changed: forget the rows.
    pub fn reload(&self) {
        self.lock().drop_rows();
    }

    fn set_region(&self) -> Option<String> {
        ServicesConfig::load(&self.services).ok()?.region(ServiceId::AppleTv)
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The state, without the rows of the time before a login or a logout.
    fn current(&self) -> MutexGuard<'_, State> {
        let account = appletv_login::load(&self.dir).is_some();
        let mut st = self.lock();
        if st.account != account {
            st.drop_rows();
            st.account = account;
        }
        st
    }

    /// The home answer with the login `c`.
    fn account_home(&self, c: Cookies) -> Res<Value> {
        let region = account_region(&self.client, &c.user_token(), &mut || (self.refresh)()).map_err(auth_error)?;
        // The update writes new login data.
        let c = appletv_login::load(&self.dir).unwrap_or(c);
        let mut api = self.client.headers(&c.user_token()).map_err(auth_error)?.media();
        // The same site: a cookie and no `origin` (APPLETV-OBS7 section 2.1).
        api.push(("cookie", cookie_header(&c, appletv_login::COOKIE_NAMES)));
        let v = self.fetch(Some(&region.storefront), &without_tokens(api.clone()), &api)?;
        crate::login_lastok::record(ServiceId::AppleTv);
        Ok(v)
    }

    /// The home answer without a login: general headers only (APPLETV-OBS1 section 4).
    fn guest_home(&self) -> Res<Value> {
        let mut general = appletv_auth::browser_headers();
        general.push(("referer", format!("{WEB}/")));
        // No page of the browse window takes a URL yet.
        self.fetch(guest_region(None, self.set_region()).as_deref(), &general, &general)
    }

    /// The page of `region` (None: the one the service gives), then the home with its parameters.
    fn fetch(&self, region: Option<&str>, page: &HeaderList, api: &HeaderList) -> Res<Value> {
        let html = self.page(region, page)?;
        let params = page_params(&html).map_err(|e| {
            eprintln!("[appletv] home: {e:#}");
            CatalogError::Parse("home page: parameters".into())
        })?;
        let mut url = self.web.join(HOME).expect("home address");
        url.query_pairs_mut().extend_pairs(&params);
        let a = self.get(&url, api)?;
        if a.status != 200 {
            return Err(CatalogError::Api(format!("home: HTTP {}", a.status)));
        }
        serde_json::from_slice(&a.body).map_err(|_| CatalogError::Parse("home: not JSON".into()))
    }

    /// The HTML of the home page. A redirect is followed only on the same site and, with a
    /// `region`, only in that region: `sf` must be of the same region (REQ-ATV-010).
    fn page(&self, region: Option<&str>, headers: &HeaderList) -> Res<String> {
        let mut url = self.web.join(region.unwrap_or("")).map_err(|_| CatalogError::Parse("region".into()))?;
        for _ in 0..=MAX_REDIRECTS {
            let a = self.get(&url, headers)?;
            match a.status {
                200 => {
                    eprintln!("[appletv] home region={}", first_part(&url).unwrap_or_else(|| "-".into()));
                    return Ok(String::from_utf8_lossy(&a.body).into_owned());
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

    fn get(&self, url: &Url, headers: &HeaderList) -> Res<Answer> {
        send(&self.agent, url, headers, None).map_err(|e| {
            eprintln!("[appletv] home: {}", redact_queries(&format!("{e:#}")));
            CatalogError::Network
        })
    }

    /// The title `id` as the home has it.
    fn title(&self, id: &str) -> Option<TitleRef> {
        self.current().rows.iter().flat_map(|r| &r.items).find(|t| t.id == id).cloned()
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

// ---------------------------------------------------------------- the answer

/// The rows of a home answer, in its order. A shelf without a title to show is left out; `rank`
/// is the place in the answer.
fn rows(answer: &Value, generation: u64) -> Res<Vec<Row>> {
    let shelves = answer.pointer("/data/canvas/shelves").and_then(Value::as_array);
    let shelves = shelves.ok_or_else(|| CatalogError::Parse("home: data.canvas.shelves".into()))?;
    let row = |(rank, s): (usize, &Value)| {
        let items: Vec<TitleRef> = s.get("items")?.as_array()?.iter().filter_map(title).collect();
        let list_id = text(s, "id").unwrap_or_else(|| format!("shelf-{rank}"));
        let name = text(s, "title").unwrap_or_default();
        (!items.is_empty()).then(|| Row { rank, id: RowId { generation, list_id }, context: CONTEXT.into(), name, length: items.len(), items })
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
/// form is nearest to 16:9, the form of the cards. A cover goes before another one of that form.
fn poster(images: &Value) -> Option<Image> {
    let size = |v: &Value, n: &str| v.get(n).and_then(Value::as_f64).filter(|x| *x > 0.0);
    let one = |(name, v): (&String, &Value)| {
        let form = size(v, "width").zip(size(v, "height")).map_or(WIDE, |(w, h)| w / h);
        // Steps of 0.01: nearly the same form counts as the same.
        let off = ((form - WIDE).abs() * 100.0).round() as u64;
        Some(((off, !name.starts_with("coverArt")), form, text(v, "url")?))
    };
    let (_, form, url) = images.as_object()?.iter().filter_map(one).min_by_key(|(k, ..)| *k)?;
    let (width, height) = (IMAGE_W, (f64::from(IMAGE_W) / form).round() as u32);
    // The address can be a template: size, crop code (none) and format.
    let url = url.replace("{w}", &width.to_string()).replace("{h}", &height.to_string()).replace("{c}", "").replace("{f}", "jpg");
    Some(Image { url, width, height })
}

// ---------------------------------------------------------------- Source

impl Source for AppleCatalog {
    fn home(&self, _rows: usize, _per_row: usize) -> Res<Home> {
        let mut again = true;
        loop {
            let login = appletv_login::load(&self.dir);
            let account = login.is_some();
            let answer = match login {
                Some(c) => self.account_home(c),
                None => self.guest_home(),
            };
            // A login or a logout during the requests: the answer is not of this user.
            let changed = appletv_login::load(&self.dir).is_some() != account;
            if changed && std::mem::replace(&mut again, false) {
                continue;
            }
            let answer = answer?;
            let mut st = self.lock();
            st.drop_rows();
            st.account = account;
            st.rows = rows(&answer, st.generation)?;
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
        let t = self.title(id).ok_or_else(|| CatalogError::Api("details: the title is not in the home".into()))?;
        Ok(Details {
            id: t.id,
            kind: t.kind,
            title: t.title,
            synopsis: String::new(),
            year: None,
            maturity: None,
            runtime_s: None,
            season_count: None,
            episode_count: None,
            bookmark_s: None,
            credits_offset_s: None,
            intro_s: None,
            recap_s: None,
            request_id: None,
            track_id: None,
            backdrop: t.poster,
            current_episode: None,
            extra: Box::new(DetailsExtra::default()),
        })
    }

    /// Not an empty list: the page would say that the show has no episode.
    fn seasons(&self, _show_id: &str) -> Res<Vec<Season>> {
        Err(CatalogError::Api("Apple TV 的季與集還沒有支援".into()))
    }

    fn episodes(&self, _season_id: &str, _from: u32) -> Res<Page<Episode>> {
        Err(CatalogError::Api("Apple TV 的季與集還沒有支援".into()))
    }

    /// Not an empty page: that would say that the service has no such title.
    fn search(&self, _term: &str, _from: u32) -> Res<Page<TitleRef>> {
        Err(CatalogError::Api("Apple TV 的搜尋還沒有支援".into()))
    }

    fn continue_watching(&self) -> Res<Option<Row>> {
        Ok(None)
    }
}

#[cfg(test)]
mod tests;
