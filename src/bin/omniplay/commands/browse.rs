//! browse: home, details, seasons and episodes, search in a window (B3), and playback from the
//! details page in the same window (B3-PLAY).
//! Services (M1): the home page has one section per service. Netflix is always there. Disney+
//! is there when its login data file exists (only its presence is checked; `disney_auth` reads
//! the tokens). Disney+ titles do not play yet (M3): the details page shows `browse::NOT_WIRED`.
//! `--fake <dir>` reads a fake catalog (tests/fixtures/browse) and sends nothing to any service;
//! both services are there when `dir` has the Disney+ fake (`disney-home.json`), whatever the
//! login data. Every fake Netflix title plays the public Sintel test content with its subtitle
//! tracks.
//! Without `--fake`, the real catalogs with the logged-in accounts (qa only). Playback then uses
//! one `Msl` for the whole program (handshake at the first playback, on the catalog's `Site`).
//! `--sub-bg-opacity <0-100>`: subtitle box opacity in percent (default OMNIPLAY_SUB_BG_OPACITY, else 0).
//! Env: OMNIPLAY_SUB_LANG, OMNIPLAY_SUB_BG_OPACITY, OMNIPLAY_NO_AUDIO=1 (the old NFVIEW_ names
//! still work, see `userenv`); development: NFVIEW_UI_SCRIPT (see `browse::parse_script`),
//! NFVIEW_INJECT_NET_ERR (see `netinject`), NFVIEW_INJECT_NET_DELAY (see `netdelay`).
//! Exit code: 0 after the window closes, 1 on an error, 130 after Ctrl-C or SIGTERM.
use super::play::{fake_config, ui_config, user_error};
use anyhow::{anyhow, bail, Context, Result};
use omniplay::browse::{self, FakeFail, FakeSource, Opened, Opener, Options, Service, Services, Source};
use omniplay::catalog::{self as cat, Catalog, CatalogError};
use omniplay::disney_auth::{self, Http as _};
use omniplay::disney_catalog::{self, DisneyCatalog};
use omniplay::msl::{self, Cookies, Msl, Site};
use omniplay::service::{Res, ServiceId, TitleKey};
use omniplay::{netdelay, netflix, playreport, poster, testcontent};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

const USAGE: &str = "usage: omniplay browse [--fake <dir> [--fake-delay-ms <n>] [--fake-fail <op>:<from_s>:<to_s>]...] [--cache-dir <dir>] [--sub-bg-opacity <0-100>]\n\
  --fake-fail ops: home row details seasons episodes search continue all";

pub fn run(args: &[String]) -> Result<()> {
    omniplay::netinject::init();
    let t0 = Instant::now();
    let delay = netdelay::from_env();
    let mut fake: Option<PathBuf> = None;
    let mut fake_delay: Option<u64> = None;
    let mut fails = Vec::new();
    let mut cache_dir: Option<PathBuf> = None;
    let mut opacity: Option<String> = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().ok_or_else(|| anyhow!("{a} needs a value\n{USAGE}"));
        match a.as_str() {
            "--fake" => fake = Some(PathBuf::from(val()?)),
            "--fake-delay-ms" => fake_delay = Some(val()?.parse().context("--fake-delay-ms")?),
            "--fake-fail" => fails.push(FakeFail::parse(val()?)?),
            "--cache-dir" => cache_dir = Some(PathBuf::from(val()?)),
            "--sub-bg-opacity" => opacity = Some(val()?.clone()),
            _ => bail!("unknown option {a}\n{USAGE}"),
        }
    }
    let opacity = omniplay::subs_render::bg_opacity(opacity.as_deref());
    let mut posters = poster::Config::default();
    if let Some(d) = cache_dir {
        posters.cache_dir = d;
    }
    let mut services = Services::new();
    match fake {
        Some(dir) => {
            let mut f = FakeSource::load(&dir)?;
            if let Some(ms) = fake_delay {
                f.delay = Duration::from_millis(ms);
            }
            f.fail.extend(fails);
            eprintln!("[browse] fake catalog {} rows={} delay_ms={} fail={:?}", dir.display(), f.row_count(), f.delay.as_millis(), f.fail);
            // Fake posters are local files or a local test server.
            posters.allow_files = true;
            posters.allow_http = true;
            let opener: Opener = Arc::new(move |key: &TitleKey| fake_open(key, opacity));
            services.insert(ServiceId::Netflix, Service { source: Arc::new(f), opener: Some(opener) });
            // `--fake-delay-ms` and `--fake-fail` are for the Netflix fake only.
            if let Some(d) = FakeSource::load_disney(&dir)? {
                eprintln!("[browse] fake catalog service=disney rows={}", d.row_count());
                services.insert(ServiceId::Disney, Service { source: Arc::new(d), opener: None });
            }
        }
        None => {
            if fake_delay.is_some() || !fails.is_empty() {
                bail!("--fake-delay-ms and --fake-fail need --fake\n{USAGE}");
            }
            let cookies = Cookies::load()?;
            let site = msl::shared(Site::fetch(&cookies)?);
            let opener = netflix_opener(cookies.clone(), site.clone(), opacity);
            services.insert(ServiceId::Netflix, Service { source: Arc::new(Catalog::new(cookies, site)), opener: Some(opener) });
            // Disney+: only whether the login data file is there (its content is read by
            // `disney_auth` at the first catalog request).
            let login = disney_auth::login_file();
            if login.exists() {
                eprintln!("[browse] service=disney logged in: added");
                services.insert(ServiceId::Disney, Service { source: Arc::new(DisneyLazy::new(login)), opener: None });
            }
        }
    }
    for (id, svc) in services.iter_mut() {
        svc.source = netdelay::wrap(*id, svc.source.clone(), delay.as_ref(), t0);
    }
    let names: Vec<&str> = services.keys().map(|s| s.name()).collect();
    eprintln!("[browse] services {}", names.join(","));
    eprintln!("[browse] poster cache {}", posters.cache_dir.display());
    let res = browse::run(services, Options { posters, title: "omniplay 瀏覽".into() });
    if browse::interrupt::interrupted() {
        // The window has closed and every engine is finished (CDM threads joined), so exit() is safe.
        eprintln!("interrupted");
        std::process::exit(browse::interrupt::EXIT);
    }
    res
}

/// `--fake`: every title plays Sintel (public test content, no Netflix request) with its
/// subtitle tracks. Progress reports are only written to the log.
fn fake_open(key: &TitleKey, opacity: u8) -> Result<Opened> {
    let id = &key.id;
    eprintln!("[browse] fake play id={id}: sintel");
    let source = testcontent::sintel().source();
    let audio = source.audio.iter().map(|a| a.name.clone()).collect();
    let cfg = fake_config(format!("omniplay browse {id}"), audio, opacity);
    Ok(Opened { source, cfg, link: playreport::Link::fake() })
}

/// Real account: `netflix::open_title` with one `Msl` for the whole program, made at the
/// first playback on the catalog's shared `Site`. Errors as `omniplay play`.
fn netflix_opener(cookies: Cookies, site: Arc<RwLock<Site>>, opacity: u8) -> Opener {
    let shared: Mutex<Option<Arc<Msl>>> = Mutex::new(None);
    Arc::new(move |key: &TitleKey| {
        let id = key.netflix_id().ok_or_else(|| anyhow!("無法播放這部影片。"))?;
        let msl = {
            let mut g = shared.lock().unwrap_or_else(|e| e.into_inner());
            match &*g {
                Some(m) => m.clone(),
                None => {
                    eprintln!("site ok; MSL handshake...");
                    let m = Arc::new(Msl::handshake(cookies.clone(), site.clone()).map_err(|e| user_error(e, "無法建立播放連線。請檢查網路後重新播放。"))?);
                    eprintln!("handshake ok");
                    *g = Some(m.clone());
                    m
                }
            }
        };
        let (source, title, ids) = netflix::open_title(msl.clone(), id).map_err(|e| user_error(e.detail, e.message))?;
        let audio = source.audio.iter().map(|a| a.name.clone()).collect();
        let cfg = ui_config(&title, audio, opacity);
        let ui_version = msl::read_site(&site).ui_version.clone();
        Ok(Opened { source, cfg, link: playreport::Link::netflix(msl, ids, ui_version) })
    })
}

/// The Disney+ catalog, made at its first request (on a request thread): the public login page
/// (client id), the SDK configuration (endpoints), then `DisneyCatalog` with the tokens of the
/// login data file. A failed start is tried again at the next request.
struct DisneyLazy {
    login: PathBuf,
    catalog: Mutex<Option<Arc<DisneyCatalog>>>,
}

/// The public Disney+ login page (the same page as `disney_auth` and `disney_play`).
const DISNEY_LOGIN_PAGE: &str = "https://www.disneyplus.com/identity/login";

impl DisneyLazy {
    fn new(login: PathBuf) -> DisneyLazy {
        DisneyLazy { login, catalog: Mutex::new(None) }
    }

    fn catalog(&self) -> Res<Arc<DisneyCatalog>> {
        let mut g = self.catalog.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(c) = &*g {
            return Ok(c.clone());
        }
        let c = Arc::new(disney_connect(&self.login).map_err(|e| {
            // Names and statuses only (the errors of `disney_auth` carry no token).
            eprintln!("[disney] catalog start failed: {e:#}");
            if disney_auth::is_login_expired(&e) { CatalogError::NotLoggedIn("disney") } else { CatalogError::Network }
        })?);
        *g = Some(c.clone());
        Ok(c)
    }
}

impl Source for DisneyLazy {
    fn home(&self, rows: usize, per_row: usize) -> Res<cat::Home> {
        self.catalog()?.home(rows, per_row)
    }
    fn row_op(&self, old: &cat::Row, from: u32, rows: usize, per_row: usize) -> Res<cat::RowOutcome> {
        self.catalog()?.row_op(old, from, rows, per_row)
    }
    fn details(&self, id: &str) -> Res<cat::Details> {
        self.catalog()?.details(id)
    }
    fn seasons(&self, show_id: &str) -> Res<Vec<cat::Season>> {
        self.catalog()?.seasons(show_id)
    }
    fn episodes(&self, season_id: &str, from: u32) -> Res<cat::Page<cat::Episode>> {
        self.catalog()?.episodes(season_id, from)
    }
    fn search(&self, term: &str, from: u32) -> Res<cat::Page<cat::TitleRef>> {
        self.catalog()?.search(term, from)
    }
    fn continue_watching(&self) -> Res<Option<cat::Row>> {
        self.catalog()?.continue_watching()
    }
}

/// One GET of a public Disney+ page with the web client's User-Agent.
fn disney_get(http: &disney_auth::NetHttp, url: &str, what: &str) -> Result<String> {
    let req = disney_auth::Req {
        method: "GET",
        url: url.into(),
        headers: vec![("User-Agent".into(), disney_auth::USER_AGENT.into()), ("Accept-Language".into(), "en-US".into())],
        body: None,
    };
    let r = http.send(&req)?;
    if r.status != 200 {
        bail!("Disney+ {what}: HTTP {}", r.status);
    }
    Ok(r.body)
}

/// The explore endpoints of the SDK configuration (`services.explore.client.endpoints`): name
/// to URL template. Only https URLs.
fn explore_endpoints(cfg: &Value) -> Result<HashMap<String, String>> {
    let list = cfg.pointer("/services/explore/client/endpoints").and_then(Value::as_object).ok_or_else(|| anyhow!("Disney+ SDK config: no explore endpoints"))?;
    Ok(list
        .iter()
        .filter_map(|(k, v)| Some((k.clone(), v.get("href")?.as_str()?.to_string())))
        .filter(|(_, h)| h.starts_with("https://"))
        .collect())
}

fn disney_connect(login: &std::path::Path) -> Result<DisneyCatalog> {
    let http = disney_auth::NetHttp::new();
    let web = disney_auth::parse_web_client(&disney_get(&http, DISNEY_LOGIN_PAGE, "login page")?)?;
    let cfg: Value = serde_json::from_str(&disney_get(&http, &disney_auth::config_url(&web.client_id), "SDK config")?).map_err(|_| anyhow!("Disney+ SDK config is not JSON"))?;
    let auth = disney_auth::parse_endpoints(&cfg)?;
    let explore = explore_endpoints(&cfg)?;
    let token = DisneyToken { http, web, auth, login: login.to_path_buf(), lock: Mutex::new(()) };
    eprintln!("[disney] catalog ready endpoints={}", explore.len());
    Ok(DisneyCatalog::new(explore, disney_catalog::Session::default(), Box::new(token)))
}

/// The access token of the login data file, refreshed by `disney_auth::Session` when needed.
struct DisneyToken {
    http: disney_auth::NetHttp,
    web: disney_auth::WebClient,
    auth: disney_auth::Endpoints,
    login: PathBuf,
    /// One refresh at a time (a refresh rewrites the login data file).
    lock: Mutex<()>,
}

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl disney_catalog::AccessToken for DisneyToken {
    fn access_token(&self) -> Res<String> {
        let _g = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let api = disney_auth::Api::from_parts(&self.http, self.web.clone(), self.auth.clone(), unix_now);
        match disney_auth::Session::open(api, &self.login).and_then(|mut s| s.access_token()) {
            Ok(t) => Ok(t.expose().to_string()),
            Err(e) if disney_auth::is_login_expired(&e) => Err(CatalogError::NotLoggedIn("disney")),
            Err(e) => {
                eprintln!("[disney] access token: {e:#}");
                Err(CatalogError::Network)
            }
        }
    }
}
