//! browse: home, details, seasons and episodes, search in a window (B3), and playback from the
//! details page in the same window (B3-PLAY).
//! Services (M1): the home page has one section per service. Netflix is always there. Disney+
//! is there when its login data file exists (only its presence is checked; `disney_auth` reads
//! the tokens). On Windows the Disney+ section is always there and says it is not supported
//! (DEF-DSN-WIN-ENTRY). Apple TV is there when its login data file exists or `services.json` has a
//! region for it (REQ-ATV-011 (c)). A title plays with the opener of its service (M3, REQ-MSV-020):
//! Netflix `netflix_opener`, Disney+ `disney_opener`, Apple TV `appletv_opener`; the log line
//! `play service=<name>` names it.
//! `--fake <dir>` reads a fake catalog (tests/fixtures/browse) and sends nothing to any service;
//! both services are there when `dir` has the Disney+ fake (`disney-home.json`), whatever the
//! login data. Every fake Netflix title plays the public Sintel test content with its subtitle
//! tracks; every fake Disney+ title plays the public Axinom cbcs HLS test content
//! (`disney_open::open_test`).
//! Without `--fake`, the real catalogs with the logged-in accounts (qa only). Netflix playback
//! then uses one `Msl` for the whole program (handshake at the first playback, on the catalog's
//! `Site`); Disney+ playback one `disney_play::Account` (made at the first Disney+ playback).
//! `--sub-bg-opacity <0-100>`: subtitle box opacity in percent (default OMNIPLAY_SUB_BG_OPACITY, else 0).
//! Env: OMNIPLAY_SUB_LANG, OMNIPLAY_SUB_BG_OPACITY, OMNIPLAY_NO_AUDIO=1 (the old NFVIEW_ names
//! still work, see `userenv`); development: NFVIEW_UI_SCRIPT (see `browse::parse_script`),
//! NFVIEW_INJECT_NET_ERR (see `netinject`), NFVIEW_INJECT_NET_DELAY (see `netdelay`),
//! NFVIEW_FAKE_AUTH_EXPIRED (see `parse_expired`).
//! Login expired (M5): each service has login hooks (`browse_relogin::Auth`): its login data
//! file (only the modification time is read), a reload of the login data, and the catalog cache
//! directory. A Netflix login that is expired at the start (`Site::fetch` not logged in) no
//! longer ends the program: the Netflix section shows its catalog cache and the re-login screen.
//! Exit code: 0 after the window closes, 1 on an error, 130 after Ctrl-C or SIGTERM.
use super::disney_open;
use super::play::{fake_config, ui_config, user_error};
use anyhow::{anyhow, bail, Context, Result};
use omniplay::appletv_catalog::AppleCatalog;
use omniplay::appletv_play;
use omniplay::browse::{self, FakeFail, FakeSource, Opened, Opener, Options, Service, Services, Source};
use omniplay::browse_relogin::{self, Auth, Auths};
use omniplay::catalog::{self as cat, Catalog, CatalogError};
use omniplay::disney_auth::{self, Http as _};
use omniplay::disney_catalog::{self, DisneyCatalog};
use omniplay::disney_grid;
use omniplay::disney_play::{self, Account, BrowseProfile};
use omniplay::msl::{self, Cookies, Msl, Site};
use omniplay::service::{NavPage, PageError, Profile, ProfileError, Res, Secret, ServiceId, TitleKey};
use omniplay::trailer::{self, TrailerOpener};
use omniplay::{events, netdelay, netflix, playreport, poster, testcontent, youtube_play};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant, SystemTime};

const USAGE: &str = "usage: omniplay browse [--fake <dir> [--fake-delay-ms <n>] [--fake-fail [<service>.]<op>:<from_s>:<to_s>]...] [--cache-dir <dir>] [--sub-bg-opacity <0-100>]\n\
  --fake-fail ops: home row details seasons episodes search continue play license all; services: netflix (default) disney";

/// The options of `browse`, as parsed.
struct Args {
    fake: Option<PathBuf>,
    fake_delay: Option<u64>,
    fails: Vec<FakeFail>,
    cache_dir: Option<PathBuf>,
    opacity: Option<String>,
}

fn parse(args: &[String]) -> Result<Args> {
    let mut p = Args { fake: None, fake_delay: None, fails: Vec::new(), cache_dir: None, opacity: None };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().ok_or_else(|| anyhow!("{a} needs a value\n{USAGE}"));
        match a.as_str() {
            "--fake" => p.fake = Some(PathBuf::from(val()?)),
            "--fake-delay-ms" => p.fake_delay = Some(val()?.parse().context("--fake-delay-ms")?),
            "--fake-fail" => p.fails.push(FakeFail::parse(val()?)?),
            "--cache-dir" => p.cache_dir = Some(PathBuf::from(val()?)),
            "--sub-bg-opacity" => p.opacity = Some(val()?.clone()),
            _ => bail!("unknown option {a}\n{USAGE}"),
        }
    }
    Ok(p)
}

pub fn run(args: &[String]) -> Result<()> {
    omniplay::netinject::init();
    let t0 = Instant::now();
    let delay = netdelay::from_env();
    let Args { fake, fake_delay, fails, cache_dir, opacity } = parse(args)?;
    let opacity = omniplay::subs_render::bg_opacity(opacity.as_deref());
    // Fake data mode (REQ-CLI-063): catalog and poster caches under `omniplay/fake/`.
    let fake_cache = omniplay::userenv::state_dirs().cache;
    let mut posters = poster::Config::default();
    if let Some(c) = &fake_cache {
        posters.cache_dir = c.join("posters");
    }
    if let Some(d) = cache_dir {
        posters.cache_dir = d;
    }
    let expired = parse_expired(&std::env::var("NFVIEW_FAKE_AUTH_EXPIRED").unwrap_or_default());
    let mut services = Services::new();
    let mut auth = Auths::new();
    // The YouTube pages (Y-UI): a page of the top bar, not a service of the home. Not on Windows
    // (REQ-YT-060: WebKitGTK has no Windows build).
    #[allow(unused_mut)]
    let mut youtube: Option<Arc<dyn omniplay::browse_youtube::YtSource>> = None;
    // Windows: playback is path B in a window of its own (`--fake`: the PlayReady test content,
    // X1-WIN-PLAY-TEST; else Netflix, X1-windows-play, set below). Elsewhere the engine plays in
    // the browse window.
    #[allow(unused_mut)]
    let mut youtube_opener: Option<Opener> = None;
    #[allow(unused_mut)]
    let mut external: Option<omniplay::browse_external::Player> = None;
    #[cfg(windows)]
    let style = {
        use omniplay::platform::windows::mfbrowse;
        mfbrowse::Style { sub_bg_opacity: opacity }
    };
    #[cfg(windows)]
    if fake.is_some() {
        use omniplay::platform::windows::mfbrowse;
        let style = style.clone();
        external = Some(Arc::new(move |req, wake| mfbrowse::start(req, wake, style.clone())));
    }
    // DEF-NF-MIDPLAY-RELOGIN: a Netflix license that says "log in again".
    let license_login;
    let base = fake_cache.map_or_else(cat::cache_base, |c| c.join("catalog"));
    match fake {
        Some(dir) => {
            let mut f = FakeSource::load(&dir)?;
            f.cache_base = Some(base.clone());
            if let Some(ms) = fake_delay {
                f.delay = Duration::from_millis(ms);
            }
            f.fail.extend(FakeFail::of(&fails, ServiceId::Netflix));
            eprintln!("[browse] fake catalog {} rows={} delay_ms={} fail={:?}", dir.display(), f.row_count(), f.delay.as_millis(), f.fail);
            // Fake posters are local files or a local test server.
            posters.allow_files = true;
            posters.allow_http = true;
            let f = Arc::new(f);
            let fl = f.clone();
            // No browser and no login data: the background update of the fake always fails.
            license_login = Some(browse::LicenseLogin {
                refresh: Arc::new(|| {
                    eprintln!("[fake] background update failed (fake)");
                    false
                }),
                fail: Some(Arc::new(move || fl.license_gate())),
            });
            let fc = f.clone();
            let opener: Opener = Arc::new(move |key: &TitleKey| {
                fc.play_gate()?;
                fake_open(key, fc.content(&key.id) == Some("angel"), opacity)
            });
            // UX-TRAILER-BTN: the fake trailers play public test content (`trailer::fake_open`).
            let ft = f.clone();
            let trailer: TrailerOpener = Arc::new(move |key: &TitleKey, _title: &TitleKey| trailer::fake_open(ft.trailer_content(&key.id), opacity));
            services.insert(ServiceId::Netflix, Service { source: f, opener: Some(opener), trailer: Some(trailer) });
            auth.insert(ServiceId::Netflix, fake_auth(netflix_login_file(), &base, ServiceId::Netflix));
            #[cfg(not(windows))]
            if let Some(y) = omniplay::browse_youtube::FakeYt::load(&dir) {
                eprintln!("[browse] fake catalog service=youtube");
                youtube = Some(Arc::new(y.with_members_only(omniplay::browse_youtube::saved_members_only())));
                // Y-WINDOWED-PLAY: every fake video plays Sintel, no YouTube request.
                youtube_opener = Some(remember_subs(ServiceId::YouTube, Arc::new(move |key: &TitleKey| fake_open(key, false, opacity))));
            }
            // `--fake-delay-ms` is for the Netflix fake only; `--fake-fail disney.<op>:..` for the Disney+ fake.
            if let Some(mut d) = FakeSource::load_disney(&dir)? {
                d.fail.extend(FakeFail::of(&fails, ServiceId::Disney));
                d.cache_base = Some(base.clone());
                eprintln!("[browse] fake catalog service=disney rows={} fail={:?}", d.row_count(), d.fail);
                let d = Arc::new(d);
                let dp = d.clone();
                let opener: Opener = Arc::new(move |key: &TitleKey| {
                    dp.play_gate()?;
                    eprintln!("[browse] fake play service=disney id={}: {}", key.id, omniplay::testcontent::HLS_CBCS.name);
                    disney_open::open_test(&key.id, opacity)
                });
                // UX-TRAILER-DSN: the fake trailers play public test content, as the Netflix fake.
                let dt = d.clone();
                let trailer: TrailerOpener = Arc::new(move |key: &TitleKey, _title: &TitleKey| trailer::fake_open(dt.trailer_content(&key.id), opacity));
                services.insert(ServiceId::Disney, Service { source: d, opener: Some(opener), trailer: Some(trailer) });
                auth.insert(ServiceId::Disney, fake_auth(disney_auth::login_file(), &base, ServiceId::Disney));
            }
        }
        None => {
            if fake_delay.is_some() || !fails.is_empty() {
                bail!("--fake-delay-ms and --fake-fail need --fake\n{USAGE}");
            }
            #[cfg(not(windows))]
            {
                youtube = Some(Arc::new(omniplay::browse_youtube::RealYt::production()));
                youtube_opener = Some(wait_then_open(omniplay::youtube_open::opener()));
            }
            let nf = Arc::new(NetflixLogin::start()?);
            let opener = netflix_opener(nf.clone(), opacity);
            let nl = nf.clone();
            license_login = Some(browse::LicenseLogin { refresh: Arc::new(move || refresh_login(&*nl)), fail: None });
            // Windows: a trailer needs a Widevine CDM challenge: no trailer. The opener above is
            // not called, the external player plays.
            let trailer = (!cfg!(windows)).then(|| netflix_trailer(nf.clone(), opacity));
            #[cfg(windows)]
            {
                let nf = nf.clone();
                external = Some(omniplay::platform::windows::mfbrowse::netflix(Arc::new(move || {
                    // This window shows the text of the error.
                    let (msl, site) = live_msl(&nf).map_err(|e| if e.is::<CatalogError>() { anyhow!(netflix::LOGIN_EXPIRED) } else { e })?;
                    let ui_version = msl::read_site(&site).ui_version.clone();
                    Ok((msl, ui_version))
                }), style));
            }
            services.insert(ServiceId::Netflix, Service { source: nf.clone(), opener: Some(opener), trailer });
            auth.insert(ServiceId::Netflix, Auth { file: netflix_login_file(), reload: Arc::new(move || nf.reload()), cache_dir: remembered_cache(&base, ServiceId::Netflix) });
            // Disney+: only whether the login data file is there (its content is read by
            // `disney_auth` at the first catalog request).
            let login = disney_auth::login_file();
            // Windows: not supported (its playback needs the CDM, REQ-XPL-025). The section is
            // there, with or without a login, and says so (`DisneyLazy::catalog`): no opener.
            if cfg!(windows) {
                let lazy = Arc::new(DisneyLazy::new(login, Arc::default()));
                services.insert(ServiceId::Disney, Service { source: lazy, opener: None, trailer: None });
            } else if login.exists() {
                eprintln!("[browse] service=disney logged in: added");
                let net: Arc<dyn disney_play::Net> = Arc::new(disney_play::UreqNet::new());
                let account = DisneyAccount::new(net, login.clone());
                let opener = disney_opener(account.clone(), opacity, disney_open::playlists());
                let lazy = Arc::new(DisneyLazy::new(login.clone(), account.browse_profile()));
                let trailer = disney_trailer(account, opacity, disney_open::playlists());
                services.insert(ServiceId::Disney, Service { source: lazy.clone(), opener: Some(opener), trailer: Some(trailer) });
                // The playback `Account` reads the login data file for each request: only the
                // catalog is made again.
                auth.insert(ServiceId::Disney, Auth { file: login, reload: Arc::new(move || lazy.reload()), cache_dir: remembered_cache(&base, ServiceId::Disney) });
            }
            // Apple TV: its login data, or a region for the catalog without a login. Not on
            // Windows: no login there.
            let atv = AppleCatalog::production();
            if !cfg!(windows) && atv.wanted() {
                eprintln!("[browse] service=appletv added");
                let atv = Arc::new(atv);
                let file = atv.login_file();
                services.insert(ServiceId::AppleTv, Service { source: atv.clone(), opener: Some(appletv_opener(atv.clone(), opacity)), trailer: None });
                auth.insert(ServiceId::AppleTv, Auth { file, reload: Arc::new(move || atv.reload()), cache_dir: Arc::new(|| None) });
            }
        }
    }
    for id in expired {
        let (Some(svc), Some(a)) = (services.get_mut(&id), auth.get_mut(&id)) else {
            eprintln!("[browse] NFVIEW_FAKE_AUTH_EXPIRED: service={} is not in this window, ignored", id.name());
            continue;
        };
        let gate = Arc::new(AuthExpired::new(id, svc.source.clone(), a.file.clone()));
        svc.source = gate.clone();
        let real = a.reload.clone();
        a.reload = Arc::new(move || {
            gate.lift_if_changed();
            real();
        });
        eprintln!("[browse] service={} fake auth expired (injected)", id.name());
    }
    for (id, svc) in services.iter_mut() {
        // NFVIEW_INJECT_NET_ERR `catalog.<service id>` (M2), then the delay of NFVIEW_INJECT_NET_DELAY.
        svc.source = netdelay::wrap(*id, browse::inject(*id, svc.source.clone()), delay.as_ref(), t0);
        svc.opener = svc.opener.take().map(|o| wait_then_open(remember_subs(*id, o)));
        svc.trailer = svc.trailer.take().map(|t| -> TrailerOpener {
            Arc::new(move |key: &TitleKey, title: &TitleKey| {
                disney_play::wait_sent();
                events::wait_sent();
                t(key, title)
            })
        });
    }
    let names: Vec<&str> = services.keys().map(|s| s.name()).collect();
    eprintln!("[browse] services {}", names.join(","));
    eprintln!("[browse] poster cache {}", posters.cache_dir.display());
    let res = browse::run(services, Options { posters, title: "omniplay 瀏覽".into(), auth, external, youtube, youtube_opener, license_login });
    // The last Disney+, Netflix and YouTube reports go out before the program ends (at most 3 s
    // each, TD-NF-FINISH-WAIT).
    disney_play::wait_sent();
    events::wait_sent();
    youtube_play::wait_sent();
    if browse::interrupt::interrupted() {
        // The window has closed and every engine is finished (CDM threads joined), so exit() is safe.
        eprintln!("interrupted");
        std::process::exit(browse::interrupt::EXIT);
    }
    res
}

/// `opener` after the `wait_sent` of `disney_play`, `events` and `youtube_play`: the end reports of
/// the last Disney+, Netflix and YouTube playback go out before the next playback starts (TD-DSN-PLAY-NITS, lead
/// decision 4; TD-NF-FINISH-WAIT). The opener runs on the start worker, not on the UI thread.
fn wait_then_open(opener: Opener) -> Opener {
    Arc::new(move |key: &TitleKey| {
        disney_play::wait_sent();
        events::wait_sent();
        youtube_play::wait_sent();
        opener(key)
    })
}

/// `opener` whose plays start with the user's subtitle choice for `service` and save a new one
/// (REQ-PLAY-125 (g)). The settings file is read at each start. The real YouTube opener does this
/// itself: its ads have no subtitles (`youtube_open`).
fn remember_subs(service: ServiceId, opener: Opener) -> Opener {
    Arc::new(move |key: &TitleKey| {
        let o = opener(key)?;
        Ok(Opened { cfg: o.cfg.remembering(service), ..o })
    })
}

/// `--fake`: every title plays Sintel (public test content, no Netflix request) with its
/// subtitle tracks. Progress reports are only written to the log. `angel`: the title has
/// `"content": "angel"` (`FakeSource::content`, PLAY-NEXT-AUDIO): it plays Angel One (5 audio
/// languages), with the Sintel subtitle tracks.
fn fake_open(key: &TitleKey, angel: bool, opacity: u8) -> Result<Opened> {
    let id = &key.id;
    eprintln!("[browse] fake play id={id}: {}", if angel { "angel" } else { "sintel" });
    let content = if angel { testcontent::angel().map_err(|e| user_error(e, "無法開始播放。請檢查網路後重新播放。"))? } else { testcontent::sintel() };
    let source = content.source();
    let audio = source.audio.iter().map(|a| a.name.clone()).collect();
    let cfg = fake_config(format!("omniplay browse {id}"), audio, opacity);
    Ok(Opened { source, cfg, link: playreport::Link::fake(), audio_source: None, quality: None, ads: None })
}

/// Real account: `netflix::open_title` with one `Msl` per login (`NetflixLogin`), made at the
/// first playback on the catalog's shared `Site`. Errors as the play command.
fn netflix_opener(login: Arc<NetflixLogin>, opacity: u8) -> Opener {
    Arc::new(move |key: &TitleKey| {
        let id = key.netflix_id().ok_or_else(|| anyhow!("無法播放這部影片。"))?;
        let ((msl, site), (source, title, ids, intro, recap)) = open_with(&*login, |(msl, _)| netflix::open_title(msl.clone(), id))?;
        let audio = source.audio.iter().map(|a| a.name.clone()).collect();
        let cfg = omniplay::ui::Config { intro, recap, ..ui_config(&title, audio, opacity) };
        let ui_version = msl::read_site(&site).ui_version.clone();
        Ok(Opened { source, cfg, link: playreport::Link::netflix(msl, ids, ui_version), audio_source: None, quality: None, ads: None })
    })
}

/// The login steps of a playback (tests replace them).
trait PlayLogin {
    type Session;
    /// The session for a playback. Login expired: `CatalogError::NotLoggedIn`.
    fn session(&self) -> Result<Self::Session>;
    /// The background update, once per run (`netflix::background_refresh`).
    fn background_refresh(&self) -> bool;
    /// The next `session` is a new one.
    fn drop_msl(&self);
}

/// The background update; when it worked, the next playback makes a new session.
fn refresh_login(login: &impl PlayLogin) -> bool {
    let ok = login.background_refresh();
    if ok {
        login.drop_msl();
    }
    ok
}

/// `open_or_refresh` with the steps of `login`.
fn open_with<L: PlayLogin, T>(login: &L, open: impl Fn(&L::Session) -> std::result::Result<T, netflix::OpenError>) -> Result<(L::Session, T)> {
    open_or_refresh(|| login.session(), open, || refresh_login(login))
}

/// Open a title with the session of `session` (DEF-NF-205000). When there is no login, or the
/// service wants a new one: `refresh` (`refresh_login`, once per run); when it worked, open 1 more
/// time with a new session. Still expired, or no update: `NotLoggedIn`.
fn open_or_refresh<S, T>(
    session: impl Fn() -> Result<S>,
    open: impl Fn(&S) -> std::result::Result<T, netflix::OpenError>,
    refresh: impl FnOnce() -> bool,
) -> Result<(S, T)> {
    let attempt = || -> Result<std::result::Result<(S, T), netflix::OpenError>> {
        let s = match session() {
            Ok(s) => s,
            Err(e) if matches!(e.downcast_ref(), Some(CatalogError::NotLoggedIn(_))) => return Ok(Err(netflix::OpenError { detail: e, message: netflix::LOGIN_EXPIRED, expired: true })),
            Err(e) => return Err(e),
        };
        Ok(open(&s).map(|t| (s, t)))
    };
    let mut r = attempt()?;
    if let Err(e) = &r
        && e.expired
    {
        eprintln!("[browse] service=netflix play: login expired, background update");
        if refresh() {
            r = attempt()?;
        }
    }
    r.map_err(|e| {
        let expired = e.expired;
        let shown = user_error(e.detail, e.message);
        if expired { CatalogError::NotLoggedIn(ServiceId::Netflix.name()).into() } else { shown }
    })
}

/// The message when the playback session cannot be made and the login is not the cause.
const NO_CONNECTION: &str = "無法建立播放連線。請檢查網路後重新播放。";

/// The `Msl` of the login (one per login, made at the first playback) and the shared `Site`. No
/// login, or it is refused: `NotLoggedIn`, for the background update and the re-login screen. A
/// network error: its message only.
fn live_msl(login: &NetflixLogin) -> Result<(Arc<Msl>, Arc<RwLock<Site>>)> {
    let live = login.live().map_err(|e| if e.expired() { e.into() } else { user_error(e.into(), NO_CONNECTION) })?;
    let (cookies, site) = (&live.cookies, &live.site);
    let mut g = live.msl.lock().unwrap_or_else(|e| e.into_inner());
    let msl = match &*g {
        Some(m) => m.clone(),
        None => {
            eprintln!("site ok; MSL handshake...");
            let m = Arc::new(Msl::handshake(cookies.clone(), site.clone()).map_err(|e| {
                let refused = netflix::is_login_refused(&e);
                let shown = user_error(e, NO_CONNECTION);
                if refused { CatalogError::NotLoggedIn(ServiceId::Netflix.name()).into() } else { shown }
            })?);
            eprintln!("handshake ok");
            *g = Some(m.clone());
            m
        }
    };
    Ok((msl, site.clone()))
}

/// Real account, UX-TRAILER-BTN: `trailer::netflix_open` with the `Msl` of the login (the
/// trailer manifest needs its cookies and site values, not its MSL keys).
fn netflix_trailer(login: Arc<NetflixLogin>, opacity: u8) -> TrailerOpener {
    Arc::new(move |key: &TitleKey, title: &TitleKey| {
        let (msl, _) = live_msl(&login)?;
        trailer::netflix_open(msl, &key.id, &title.id, opacity)
    })
}

/// The Disney+ playback `Account` of the whole program, made at the first Disney+ playback
/// (`disney_open::connect`: public login page and SDK configuration), shared by the title and the
/// trailer opener (UX-TRAILER-DSN). A failed connect is tried again at the next playback.
struct DisneyAccount {
    net: Arc<dyn disney_play::Net>,
    login: PathBuf,
    shared: Mutex<Option<Arc<Account>>>,
    /// The profile the browse window chose; the account refuses a playback of another profile
    /// (DEF-DSN-NOPLAYBACK). Kept up to date by `DisneyLazy`.
    browse: Arc<BrowseProfile>,
}

impl DisneyAccount {
    fn new(net: Arc<dyn disney_play::Net>, login: PathBuf) -> Arc<DisneyAccount> {
        Arc::new(DisneyAccount { net, login, shared: Mutex::new(None), browse: Arc::new(BrowseProfile::default()) })
    }

    /// The chosen profile of the browse window, to share with `DisneyLazy`.
    fn browse_profile(&self) -> Arc<BrowseProfile> {
        self.browse.clone()
    }

    /// The account; the first call (or the first after a failed one) connects.
    fn get(&self) -> Result<Arc<Account>> {
        let mut g = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        match &*g {
            Some(a) => Ok(a.clone()),
            None => {
                let a = disney_open::connect(self.net.clone(), &self.login)?;
                a.set_browse_profile(self.browse.clone());
                eprintln!("[browse] service=disney account ready");
                *g = Some(a.clone());
                Ok(a)
            }
        }
    }
}

/// Real account: `disney_open::open` with the shared `DisneyAccount`. Errors as the play command:
/// the message on the details page. Login expired (`PlayError::Auth`): `NotLoggedIn`, for the
/// re-login screen (DEF-NF-205000).
fn disney_opener(account: Arc<DisneyAccount>, opacity: u8, playlists: disney_open::Playlists) -> Opener {
    Arc::new(move |key: &TitleKey| {
        let t = disney_open::title_ref(&key.id).ok_or_else(|| anyhow!("無法播放這部影片。"))?;
        disney_open::open(&account.get()?, &t, opacity, &playlists).map_err(|e| match e.downcast_ref() {
            Some(disney_play::PlayError::Auth) => CatalogError::NotLoggedIn(ServiceId::Disney.name()).into(),
            _ => e,
        })
    })
}

/// Real account: `AppleCatalog::open_title` of a movie or an episode (REQ-ATV-041). No subtitles
/// (REQ-ATV-029). The observer sends the viewing progress (REQ-ATV-030).
fn appletv_opener(catalog: Arc<AppleCatalog>, opacity: u8) -> Opener {
    Arc::new(move |key: &TitleKey| {
        let appletv_play::Opened { source, observer, content_start_s } = catalog.open_title(&key.id)?;
        let audio = source.audio.iter().map(|a| a.name.clone()).collect();
        let cfg = disney_open::config(&key.id, Vec::new(), audio, opacity);
        Ok(Opened { source, cfg, link: playreport::Link::observer(observer).with_content_start(content_start_s), audio_source: None, quality: None, ads: None })
    })
}

/// Real account, UX-TRAILER-DSN: `trailer::disney_open` with the shared `DisneyAccount`; the key
/// is the `resourceId` of the page's `trailer` action.
fn disney_trailer(account: Arc<DisneyAccount>, opacity: u8, playlists: disney_open::Playlists) -> TrailerOpener {
    Arc::new(move |key: &TitleKey, _title: &TitleKey| trailer::disney_open(&account.get()?, &key.id, opacity, |url| playlists(url)))
}

/// The Disney+ catalog, made at its first request (on a request thread): the public login page
/// (client id), the SDK configuration (endpoints), then `DisneyCatalog` with the tokens of the
/// login data file. A failed start is tried again at the next request.
struct DisneyLazy {
    login: PathBuf,
    catalog: Mutex<Option<Arc<DisneyCatalog>>>,
    /// The profile list and the chosen profile, for the playback check (DEF-DSN-NOPLAYBACK).
    browse: Arc<BrowseProfile>,
}

/// An error that can say "the login expired".
trait ExpiredErr {
    fn expired(&self) -> bool;
}

impl ExpiredErr for CatalogError {
    fn expired(&self) -> bool {
        matches!(self, CatalogError::NotLoggedIn(_))
    }
}

impl ExpiredErr for PageError {
    fn expired(&self) -> bool {
        matches!(self, PageError::Failed(e) if e.expired())
    }
}

impl ExpiredErr for ProfileError {
    fn expired(&self) -> bool {
        matches!(self, ProfileError::Failed(e) if e.expired())
    }
}

/// `first` said "login expired": run `again` (the catalog made again) and take its result.
fn retry_expired<T, E: ExpiredErr>(first: Result<T, E>, again: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
    match first {
        Err(e) if e.expired() => again(),
        r => r,
    }
}

impl DisneyLazy {
    fn new(login: PathBuf, browse: Arc<BrowseProfile>) -> DisneyLazy {
        DisneyLazy { login, catalog: Mutex::new(None), browse }
    }

    /// Re-login (M5): make the catalog again at the next request (it reads the login data file).
    fn reload(&self) {
        // A re-login: the next expiry may be updated in the background again (REQ-MSV-084).
        omniplay::disney_login_browser::reset_refresh();
        *self.catalog.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// One request. When it says "login expired" after the catalog was made (the refresh token
    /// ended during the run), the catalog is dropped and made again, which runs the background
    /// update once per run; on success the request goes out again (REQ-MSV-084, REQ-DSN-031).
    fn call<T, E: From<CatalogError> + ExpiredErr>(&self, f: impl Fn(&DisneyCatalog) -> Result<T, E>) -> Result<T, E> {
        let run = || -> Result<T, E> { f(&*self.catalog()?) };
        retry_expired(run(), || {
            *self.catalog.lock().unwrap_or_else(|e| e.into_inner()) = None;
            run()
        })
    }

    fn catalog(&self) -> Res<Arc<DisneyCatalog>> {
        // DEF-DSN-WIN-ENTRY: no request and no login data read; the screen shows this text.
        if cfg!(windows) {
            return Err(CatalogError::Api(disney_auth::DisneyError::UnsupportedOs.to_string()));
        }
        let mut g = self.catalog.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(c) = &*g {
            return Ok(c.clone());
        }
        // Login expired: one background update (no window), then the request again
        // (REQ-MSV-084). A failure is the expired state (REQ-MSV-085).
        let first = disney_connect(&self.login);
        let c = Arc::new(omniplay::netflix::retry_after_refresh(first, disney_auth::is_login_expired, omniplay::disney_login_browser::background_refresh, || disney_connect(&self.login)).map_err(|e| {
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
        self.call(|c| c.home(rows, per_row))
    }
    fn row_op(&self, old: &cat::Row, from: u32, rows: usize, per_row: usize) -> Res<cat::RowOutcome> {
        self.call(|c| c.row_op(old, from, rows, per_row))
    }
    fn details(&self, id: &str) -> Res<cat::Details> {
        self.call(|c| c.details(id))
    }
    fn seasons(&self, show_id: &str) -> Res<Vec<cat::Season>> {
        self.call(|c| c.seasons(show_id))
    }
    fn episodes(&self, season_id: &str, from: u32) -> Res<cat::Page<cat::Episode>> {
        self.call(|c| c.episodes(season_id, from))
    }
    fn search(&self, term: &str, from: u32) -> Res<cat::Page<cat::TitleRef>> {
        self.call(|c| c.search(term, from))
    }
    fn continue_watching(&self) -> Res<Option<cat::Row>> {
        self.call(|c| c.continue_watching())
    }
    fn profiles(&self) -> Result<Vec<Profile>, ProfileError> {
        let list = self.call(|c| c.profiles())?;
        self.browse.set_list(list.iter().map(|p| p.id.clone()).collect());
        Ok(list)
    }
    fn detail_more(&self, id: &str) -> Res<cat::DetailMore> {
        self.call(|c| c.detail_more(id))
    }
    fn card_modal(&self, id: &str) -> Res<Option<cat::DetailModal>> {
        self.call(|c| c.card_modal(id))
    }
    fn person(&self, id: u64) -> Result<cat::PersonPage, PageError> {
        self.call(|c| c.person(id))
    }
    fn genre(&self, id: u64, rows: usize, per_row: usize) -> Result<cat::GenrePage, PageError> {
        self.call(|c| c.genre(id, rows, per_row))
    }
    fn genre_more(&self, more: &cat::GenreMore, rows: usize, per_row: usize) -> Result<cat::GenrePage, PageError> {
        self.call(|c| c.genre_more(more, rows, per_row))
    }
    /// `pin` is moved on; when the catalog cannot start, it is dropped (zeroed) here.
    fn switch_profile(&self, id: &str, pin: Option<Secret>) -> Result<(), ProfileError> {
        self.catalog()?.switch_profile(id, pin)?;
        self.browse.set_current(id);
        Ok(())
    }
    /// The fixed list: the catalog is not made, no request (UX-NAV-DSN lead decision 1).
    fn pages(&self) -> Vec<NavPage> {
        disney_catalog::PAGES.to_vec()
    }
    fn page(&self, kind: NavPage, rows: usize, per_row: usize) -> std::result::Result<cat::Home, PageError> {
        self.call(|c| c.page(kind, rows, per_row))
    }
    /// UX-NAV-DSN-GRID: 電影 and 影集 are grid pages with tabs.
    fn grid(&self, kind: NavPage) -> std::result::Result<disney_grid::GridPage, PageError> {
        self.call(|c| c.grid(kind))
    }
    fn grid_set(&self, tab: &disney_grid::GridSetRef, after: Option<&str>) -> Res<disney_grid::GridSet> {
        self.call(|c| c.grid_set(tab, after))
    }
}

/// `NFVIEW_FAKE_AUTH_EXPIRED=<service id>[,<service id>]` (M5, docs/multiservice/plan.md 9):
/// the services whose login counts as expired. An unknown id prints one warning and is ignored.
fn parse_expired(s: &str) -> Vec<ServiceId> {
    let mut out = Vec::new();
    for part in s.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        match [ServiceId::Netflix, ServiceId::Disney, ServiceId::AppleTv].into_iter().find(|id| id.name() == part) {
            Some(id) if !out.contains(&id) => out.push(id),
            Some(_) => {}
            None => eprintln!("[browse] NFVIEW_FAKE_AUTH_EXPIRED: unknown service id, ignored"),
        }
    }
    out
}

/// The Netflix login data file (`Cookies::load` reads it). Only its modification time is used
/// here. Fake data mode: `omniplay/fake/netflix/cookies.json` (REQ-CLI-063).
fn netflix_login_file() -> PathBuf {
    omniplay::userenv::netflix_dir().join("cookies.json")
}

/// The catalog cache to read when the login of `id` expired: the profile remembered in
/// `services.json` (lead #205 point 4), read at each use. None: no remembered profile.
fn remembered_cache(base: &Path, id: ServiceId) -> Arc<dyn Fn() -> Option<PathBuf> + Send + Sync> {
    let base = base.to_path_buf();
    Arc::new(move || omniplay::catalog_cache::remembered_dir(&base, id, &omniplay::userenv::services_file()))
}

/// Login hooks of a `--fake` service: the login data file path under `omniplay/fake/`
/// (REQ-CLI-063), nothing to reload. The fakes write their cache as `browse::FAKE_PROFILE`;
/// it is read when `services.json` remembers that profile.
fn fake_auth(file: PathBuf, base: &Path, id: ServiceId) -> Auth {
    Auth { file, reload: Arc::new(|| {}), cache_dir: remembered_cache(base, id) }
}

/// `NFVIEW_FAKE_AUTH_EXPIRED` of one service: every call fails as "not logged in" without
/// reaching the catalog. The login data file is not changed. The injection ends at the first
/// reload after the file's modification time changed (`lift_if_changed`), so a re-login can be
/// tested with `touch` (REQ-MSV-042, 043).
struct AuthExpired {
    service: ServiceId,
    inner: Arc<dyn Source>,
    file: PathBuf,
    on: AtomicBool,
    /// Modification time at the start (None: no file).
    seen: Mutex<Option<SystemTime>>,
}

impl AuthExpired {
    fn new(service: ServiceId, inner: Arc<dyn Source>, file: PathBuf) -> AuthExpired {
        let seen = Mutex::new(browse_relogin::mtime(&file));
        AuthExpired { service, inner, file, on: AtomicBool::new(true), seen }
    }

    /// End the injection when the login data file changed since the start.
    fn lift_if_changed(&self) {
        let now = browse_relogin::mtime(&self.file);
        let mut seen = self.seen.lock().unwrap_or_else(|e| e.into_inner());
        if now != *seen {
            *seen = now;
            if self.on.swap(false, Ordering::SeqCst) {
                eprintln!("[browse] service={} fake auth expired: lifted (login file changed)", self.service.name());
            }
        }
    }

    fn gate(&self) -> Res<()> {
        if self.on.load(Ordering::SeqCst) { Err(CatalogError::NotLoggedIn(self.service.name())) } else { Ok(()) }
    }
}

impl Source for AuthExpired {
    fn home(&self, rows: usize, per_row: usize) -> Res<cat::Home> {
        self.gate()?;
        self.inner.home(rows, per_row)
    }
    fn page_events(&self) -> omniplay::service::PageEvents {
        self.inner.page_events()
    }
    fn notifications(&self) -> Option<Vec<omniplay::catalog_pinot::Notification>> {
        self.inner.notifications()
    }
    fn update_page(&self, event: omniplay::service::PageEvent, rows: usize, per_row: usize) -> Res<omniplay::service::PageUpdate> {
        self.gate()?;
        self.inner.update_page(event, rows, per_row)
    }
    fn row_op(&self, old: &cat::Row, from: u32, rows: usize, per_row: usize) -> Res<cat::RowOutcome> {
        self.gate()?;
        self.inner.row_op(old, from, rows, per_row)
    }
    fn details(&self, id: &str) -> Res<cat::Details> {
        self.gate()?;
        self.inner.details(id)
    }
    fn seasons(&self, show_id: &str) -> Res<Vec<cat::Season>> {
        self.gate()?;
        self.inner.seasons(show_id)
    }
    fn episodes(&self, season_id: &str, from: u32) -> Res<cat::Page<cat::Episode>> {
        self.gate()?;
        self.inner.episodes(season_id, from)
    }
    fn search(&self, term: &str, from: u32) -> Res<cat::Page<cat::TitleRef>> {
        self.gate()?;
        self.inner.search(term, from)
    }
    fn continue_watching(&self) -> Res<Option<cat::Row>> {
        self.gate()?;
        self.inner.continue_watching()
    }
    fn after_play(&self, id: &str) {
        self.inner.after_play(id)
    }
    fn profiles(&self) -> std::result::Result<Vec<Profile>, ProfileError> {
        self.gate()?;
        self.inner.profiles()
    }
    fn switch_profile(&self, id: &str, pin: Option<Secret>) -> std::result::Result<(), ProfileError> {
        self.gate()?;
        self.inner.switch_profile(id, pin)
    }
    /// No request: the top bar shows the pages of the fake also while its login is expired.
    fn pages(&self) -> Vec<NavPage> {
        self.inner.pages()
    }
    fn page(&self, kind: NavPage, rows: usize, per_row: usize) -> std::result::Result<cat::Home, PageError> {
        self.gate()?;
        self.inner.page(kind, rows, per_row)
    }
    fn feed(&self, kind: NavPage, rows: usize, per_row: usize) -> std::result::Result<cat::FeedPage, PageError> {
        self.gate()?;
        self.inner.feed(kind, rows, per_row)
    }
    fn grid(&self, kind: NavPage) -> std::result::Result<disney_grid::GridPage, PageError> {
        self.gate()?;
        self.inner.grid(kind)
    }
    fn grid_set(&self, tab: &disney_grid::GridSetRef, after: Option<&str>) -> Res<disney_grid::GridSet> {
        self.gate()?;
        self.inner.grid_set(tab, after)
    }
    fn detail_more(&self, id: &str) -> Res<cat::DetailMore> {
        self.gate()?;
        self.inner.detail_more(id)
    }
    fn card_modal(&self, id: &str) -> Res<Option<cat::DetailModal>> {
        self.gate()?;
        self.inner.card_modal(id)
    }
    fn person(&self, id: u64) -> Result<cat::PersonPage, PageError> {
        self.gate().map_err(PageError::Failed)?;
        self.inner.person(id)
    }
    fn genre(&self, id: u64, rows: usize, per_row: usize) -> Result<cat::GenrePage, PageError> {
        self.gate().map_err(PageError::Failed)?;
        self.inner.genre(id, rows, per_row)
    }
    fn genre_more(&self, more: &cat::GenreMore, rows: usize, per_row: usize) -> Result<cat::GenrePage, PageError> {
        self.gate().map_err(PageError::Failed)?;
        self.inner.genre_more(more, rows, per_row)
    }
    fn list_supported(&self) -> bool {
        self.inner.list_supported()
    }
    fn set_in_list(&self, id: &str, add: bool) -> Res<bool> {
        self.gate()?;
        self.inner.set_in_list(id, add)
    }
    fn remind_supported(&self) -> bool {
        self.inner.remind_supported()
    }
    fn set_reminder(&self, id: &str, add: bool) -> Res<omniplay::service::Reminder> {
        self.gate()?;
        self.inner.set_reminder(id, add)
    }
    fn thumb_supported(&self) -> bool {
        self.inner.thumb_supported()
    }
    fn set_thumb(&self, id: &str, up: bool) -> Res<bool> {
        self.gate()?;
        self.inner.set_thumb(id, up)
    }
}

/// One Netflix login: the cookies, the `Site`, the catalog and the playback `Msl` (made at the
/// first playback).
struct NetflixLive {
    cookies: Cookies,
    site: Arc<RwLock<Site>>,
    catalog: Arc<Catalog>,
    msl: Mutex<Option<Arc<Msl>>>,
}

/// The connect function of `NetflixLogin` (tests replace it).
type Connect = fn() -> Result<Arc<NetflixLive>>;

/// The background update of `NetflixLogin` (tests replace it). None: no login that runs, the
/// cookies come from the login data file.
type Refresh = fn(Option<&Cookies>) -> bool;

/// The Netflix login of the real account (M5). The first call after `reload` reads the login data
/// file and `/browse` again (after `omniplay login netflix` in a terminal); until then every call is "not logged in".
/// Netflix removed at the start (M6, `services.json`): not started, no request. The first call
/// after it is added back connects (`live`, TD-MSV-LAZY).
struct NetflixLogin {
    /// None: not started.
    live: Mutex<Option<Res<Arc<NetflixLive>>>>,
    connect: Connect,
    refresh: Refresh,
}

impl PlayLogin for NetflixLogin {
    type Session = (Arc<Msl>, Arc<RwLock<Site>>);

    fn session(&self) -> Result<Self::Session> {
        live_msl(self)
    }

    fn background_refresh(&self) -> bool {
        (self.refresh)(self.live().ok().as_ref().map(|l| &l.cookies))
    }

    /// The shared cookies are the new ones: only the `Msl` goes (handshake). No login that runs:
    /// not started, the next use connects 1 time with the new login data file (`live`).
    fn drop_msl(&self) {
        let running = {
            let mut g = self.live.lock().unwrap_or_else(|e| e.into_inner());
            match &*g {
                Some(Ok(l)) => l.clone(),
                _ => {
                    *g = None;
                    return;
                }
            }
        };
        // Without the `live` lock: a handshake may hold this one.
        *running.msl.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

impl NetflixLogin {
    /// The login at the start. Not logged in (`Site::fetch`) is a state, not an error; other
    /// errors end the program, as before M5. Netflix removed: no connect.
    fn start() -> Result<NetflixLogin> {
        // A file that cannot be read: every service is in (as `ServiceSet::load`).
        let enabled = omniplay::svcconfig::ServicesConfig::load(&omniplay::userenv::services_file()).map_or(true, |c| c.enabled(ServiceId::Netflix));
        Self::start_with(enabled, Self::connect)
    }

    fn start_with(enabled: bool, connect: Connect) -> Result<NetflixLogin> {
        if !enabled {
            eprintln!("[browse] service=netflix removed: not started");
            return Ok(NetflixLogin { live: Mutex::new(None), connect, refresh: Self::refresh });
        }
        let live = match connect() {
            Ok(l) => Ok(l),
            Err(e) if Self::not_logged_in(&e) || Self::no_login_file(&e) => {
                eprintln!("[browse] service=netflix not logged in at the start");
                Err(CatalogError::NotLoggedIn(ServiceId::Netflix.name()))
            }
            Err(e) => return Err(e),
        };
        Ok(NetflixLogin { live: Mutex::new(Some(live)), connect, refresh: Self::refresh })
    }

    fn refresh(cookies: Option<&Cookies>) -> bool {
        match cookies {
            Some(c) => netflix::background_refresh(c),
            None => Cookies::load().is_ok_and(|c| netflix::background_refresh(&c)),
        }
    }

    fn connect() -> Result<Arc<NetflixLive>> {
        let cookies = Cookies::load()?;
        // Login expired: one background update with the dedicated profile, then the request again
        // (REQ-MSV-084). A failure is the expired state (REQ-MSV-085).
        let site = netflix::retry_after_refresh(
            Site::fetch(&cookies),
            Self::not_logged_in,
            || netflix::background_refresh(&cookies),
            || Site::fetch(&cookies),
        )?;
        // A request worked: the last check time of the account hub (TD-LOGIN-LASTOK).
        omniplay::login_lastok::record(omniplay::service::ServiceId::Netflix);
        let site = msl::shared(site);
        let catalog = Arc::new(Catalog::new(cookies.clone(), site.clone()));
        Ok(Arc::new(NetflixLive { cookies, site, catalog, msl: Mutex::new(None) }))
    }

    /// `Cookies::load` found no login data file: not logged in, not a program error.
    /// A file that exists but cannot be parsed stays an error.
    fn no_login_file(e: &anyhow::Error) -> bool {
        e.downcast_ref::<std::io::Error>().is_some_and(|io| io.kind() == std::io::ErrorKind::NotFound)
    }

    fn not_logged_in(e: &anyhow::Error) -> bool {
        matches!(e.downcast_ref::<msl::SiteError>(), Some(msl::SiteError::NotLoggedIn(_)))
    }

    /// Re-login: no old login stays; the next use connects 1 time with the login data file
    /// (`live`: a network error is not kept).
    fn reload(&self) {
        // A re-login: the next expiry may be updated in the background again (REQ-MSV-084).
        netflix::reset_refresh();
        *self.live.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    fn reconnect(&self) -> Res<Arc<NetflixLive>> {
        let live = (self.connect)().map_err(|e| {
            let expired = netflix::is_login_refused(&e) || e.downcast_ref::<msl::SiteError>().is_none();
            // Not the message: it may name the file path.
            eprintln!("[browse] service=netflix reload failed not_logged_in={expired}");
            if expired { CatalogError::NotLoggedIn(ServiceId::Netflix.name()) } else { CatalogError::Network }
        });
        if live.is_ok() {
            eprintln!("[browse] service=netflix reload ok");
        }
        live
    }

    /// Not started: the first call (after Netflix is added back, `reload` or `drop_msl`) connects,
    /// under the lock, so one connect only. A network failure stays not started (the next call
    /// connects again); "not logged in" is kept until the re-login (M5).
    fn live(&self) -> Res<Arc<NetflixLive>> {
        let mut g = self.live.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(l) = &*g {
            return l.clone();
        }
        eprintln!("[browse] service=netflix first use: start");
        let l = self.reconnect();
        if !matches!(l, Err(CatalogError::Network)) {
            *g = Some(l.clone());
        }
        l
    }

    fn catalog(&self) -> Res<Arc<Catalog>> {
        Ok(self.live()?.catalog.clone())
    }
}

impl Source for NetflixLogin {
    fn home(&self, rows: usize, per_row: usize) -> Res<cat::Home> {
        Source::home(self.catalog()?.as_ref(), rows, per_row)
    }
    fn page_events(&self) -> omniplay::service::PageEvents {
        // No connect: a login that is not started or expired has no events.
        match &*self.live.lock().unwrap_or_else(|e| e.into_inner()) {
            Some(Ok(l)) => Source::page_events(l.catalog.as_ref()),
            _ => omniplay::service::PageEvents::default(),
        }
    }
    fn notifications(&self) -> Option<Vec<omniplay::catalog_pinot::Notification>> {
        // No connect: a login that is not started or expired has no notifications.
        match &*self.live.lock().unwrap_or_else(|e| e.into_inner()) {
            Some(Ok(l)) => Source::notifications(l.catalog.as_ref()),
            _ => None,
        }
    }
    fn update_page(&self, event: omniplay::service::PageEvent, rows: usize, per_row: usize) -> Res<omniplay::service::PageUpdate> {
        Source::update_page(self.catalog()?.as_ref(), event, rows, per_row)
    }
    fn row_op(&self, old: &cat::Row, from: u32, rows: usize, per_row: usize) -> Res<cat::RowOutcome> {
        Source::row_op(self.catalog()?.as_ref(), old, from, rows, per_row)
    }
    fn details(&self, id: &str) -> Res<cat::Details> {
        Source::details(self.catalog()?.as_ref(), id)
    }
    fn seasons(&self, show_id: &str) -> Res<Vec<cat::Season>> {
        Source::seasons(self.catalog()?.as_ref(), show_id)
    }
    fn episodes(&self, season_id: &str, from: u32) -> Res<cat::Page<cat::Episode>> {
        Source::episodes(self.catalog()?.as_ref(), season_id, from)
    }
    fn search(&self, term: &str, from: u32) -> Res<cat::Page<cat::TitleRef>> {
        Source::search(self.catalog()?.as_ref(), term, from)
    }
    fn continue_watching(&self) -> Res<Option<cat::Row>> {
        Source::continue_watching(self.catalog()?.as_ref())
    }
    fn after_play(&self, id: &str) {
        if let Ok(c) = self.catalog() {
            Source::after_play(c.as_ref(), id)
        }
    }
    fn profiles(&self) -> std::result::Result<Vec<Profile>, ProfileError> {
        Source::profiles(self.catalog()?.as_ref())
    }
    fn switch_profile(&self, id: &str, pin: Option<Secret>) -> std::result::Result<(), ProfileError> {
        Source::switch_profile(self.catalog()?.as_ref(), id, pin)
    }
    fn postplay(&self, id: &str) -> Option<cat::PostPlay> {
        Source::postplay(self.catalog().ok()?.as_ref(), id)
    }
    fn current(&self, ids: &[String]) -> Res<Vec<(String, cat::CurrentEp)>> {
        Source::current(self.catalog()?.as_ref(), ids)
    }
    fn detail_more(&self, id: &str) -> Res<cat::DetailMore> {
        Source::detail_more(self.catalog()?.as_ref(), id)
    }
    fn card_modal(&self, id: &str) -> Res<Option<cat::DetailModal>> {
        Source::card_modal(self.catalog()?.as_ref(), id)
    }
    fn person(&self, id: u64) -> Result<cat::PersonPage, PageError> {
        Source::person(self.catalog().map_err(PageError::Failed)?.as_ref(), id)
    }
    fn genre(&self, id: u64, rows: usize, per_row: usize) -> Result<cat::GenrePage, PageError> {
        Source::genre(self.catalog().map_err(PageError::Failed)?.as_ref(), id, rows, per_row)
    }
    fn genre_more(&self, more: &cat::GenreMore, rows: usize, per_row: usize) -> Result<cat::GenrePage, PageError> {
        Source::genre_more(self.catalog().map_err(PageError::Failed)?.as_ref(), more, rows, per_row)
    }
    /// No connect, no request: the 我的清單 button is shown also before the first use.
    fn list_supported(&self) -> bool {
        true
    }
    fn set_in_list(&self, id: &str, add: bool) -> Res<bool> {
        Source::set_in_list(self.catalog()?.as_ref(), id, add)
    }
    /// No connect, no request: the bell is shown also before the first use (UX-REMIND).
    fn remind_supported(&self) -> bool {
        true
    }
    fn set_reminder(&self, id: &str, add: bool) -> Res<omniplay::service::Reminder> {
        Source::set_reminder(self.catalog()?.as_ref(), id, add)
    }
    /// No connect, no request, as `list_supported` (UX-RATING-NF).
    fn thumb_supported(&self) -> bool {
        true
    }
    fn set_thumb(&self, id: &str, up: bool) -> Res<bool> {
        Source::set_thumb(self.catalog()?.as_ref(), id, up)
    }
    /// UX-NAV-MY: no connect, no request (as `AuthExpired::pages`): the top bar shows 我的清單
    /// also before the first use and while the login is expired.
    fn pages(&self) -> Vec<NavPage> {
        cat::PAGES.to_vec()
    }
    fn page(&self, kind: NavPage, rows: usize, per_row: usize) -> std::result::Result<cat::Home, PageError> {
        Source::page(self.catalog()?.as_ref(), kind, rows, per_row)
    }
    fn feed(&self, kind: NavPage, rows: usize, per_row: usize) -> std::result::Result<cat::FeedPage, PageError> {
        Source::feed(self.catalog().map_err(PageError::Failed)?.as_ref(), kind, rows, per_row)
    }
    fn grid(&self, kind: NavPage) -> std::result::Result<disney_grid::GridPage, PageError> {
        Source::grid(self.catalog().map_err(PageError::Failed)?.as_ref(), kind)
    }
    fn grid_set(&self, tab: &disney_grid::GridSetRef, after: Option<&str>) -> Res<disney_grid::GridSet> {
        Source::grid_set(self.catalog()?.as_ref(), tab, after)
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

/// The catalog: public login page, SDK configuration, then the session values from the
/// access token (`disney_catalog::Session::from_token`: the region, else US).
fn disney_connect(login: &Path) -> Result<DisneyCatalog> {
    let http = disney_auth::NetHttp::new();
    let web = disney_auth::parse_web_client(&disney_get(&http, disney_auth::LOGIN_PAGE, "login page")?)?;
    let cfg: Value = serde_json::from_str(&disney_get(&http, &disney_auth::config_url(&web.client_id), "SDK config")?).map_err(|_| anyhow!("Disney+ SDK config is not JSON"))?;
    let auth = disney_auth::parse_endpoints(&cfg)?;
    let explore = explore_endpoints(&cfg)?;
    let token = disney_catalog::LoginToken::new(Box::new(http), web, auth, login.to_path_buf());
    let session = disney_catalog::Session::from_token(token.access()?.expose());
    let region = session.region.as_deref().unwrap_or("default");
    eprintln!("[disney] catalog ready endpoints={} region={region}", explore.len());
    Ok(DisneyCatalog::new(explore, session, Box::new(token)))
}

#[cfg(test)]
mod tests {
    /// REQ-MSV-084, REQ-DSN-031: a request that says "login expired" after the catalog was made
    /// goes out again once, when the catalog is made again (fake connect, no browser).
    #[test]
    fn expired_request_goes_out_again() {
        use std::cell::Cell;
        let made = Cell::new(0);
        let again = || {
            made.set(made.get() + 1);
            Ok::<_, CatalogError>("data")
        };
        let nli = || Err::<&str, _>(CatalogError::NotLoggedIn("disney"));
        assert_eq!(retry_expired(nli(), again), Ok("data"));
        assert_eq!(made.get(), 1);
        // Another error, or success: no second try.
        assert_eq!(retry_expired(Err::<&str, _>(CatalogError::Network), again), Err(CatalogError::Network));
        assert_eq!(retry_expired(Ok::<_, CatalogError>("ok"), again), Ok("ok"));
        assert_eq!(made.get(), 1);
        // The retry says it again (the background update was tried): the error stays.
        assert_eq!(retry_expired(nli(), nli), Err(CatalogError::NotLoggedIn("disney")));
        assert!(PageError::Failed(CatalogError::NotLoggedIn("disney")).expired() && !PageError::Unsupported.expired());
        assert!(ProfileError::from(CatalogError::NotLoggedIn("disney")).expired() && !ProfileError::WrongPin.expired());
    }

    use super::*;
    use omniplay::disney_auth::{Secret, Tokens};
    use omniplay::platform::windows;

    /// The Windows gate of main: the `--sub-twterms` options (`subs_twterms::init`), then the
    /// command name (`windows::supported`). `browse` runs with and without `--fake`
    /// (X1-windows-play); the commands that say Linux to a service do not.
    #[test]
    fn windows_gate() {
        let runs = |argv: &[&str]| {
            let mut a: Vec<String> = argv.iter().map(|s| s.to_string()).collect();
            omniplay::subs_twterms::init(&mut a);
            windows::supported(&a)
        };
        for argv in [&[][..], &["browse"], &["browse", "--fake", "tests/fixtures/browse"], &["--sub-twterms", "on", "browse"], &["test-play", "20"], &["login", "netflix"], &["login", "disney"]] {
            assert!(runs(argv), "{argv:?}");
        }
        for argv in [
            &["--sub-twterms", "on", "catalog", "home", "--fake"][..],
            &["login", "youtube"],
            &["play", "--fake", "80000000"],
            &["test-poster", "https://example.com/a.jpg"],
        ] {
            assert!(!runs(argv), "{argv:?}");
        }
    }
    use omniplay::disney_play::{PlayError, Request};
    use omniplay::hls;
    use std::collections::VecDeque;

    fn unix_now() -> u64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
    }

    macro_rules! fixture {
        ($f:literal) => {
            include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/disney/", $f)).to_vec()
        };
    }

    /// Fake values: the tests check that no message shows them.
    const ACCESS: &str = "FAKE-ACCESS-TOKEN-M3";
    const REFRESH: &str = "FAKE-REFRESH-TOKEN-M3";
    const ENTITY: &str = "entity-00000000-0000-4000-8000-000000000001";
    const MASTER: &str = "https://cdn.example.invalid/ps01/disney/fake/ctr-all.m3u8";

    /// Fake transport: answers in order from a script of (part of the URL, status, body).
    struct FakeNet {
        script: Mutex<VecDeque<(&'static str, u16, Vec<u8>)>>,
        seen: Mutex<Vec<String>>,
    }

    impl FakeNet {
        fn new() -> Arc<FakeNet> {
            Arc::new(FakeNet { script: Mutex::default(), seen: Mutex::default() })
        }
        fn push(&self, script: Vec<(&'static str, u16, Vec<u8>)>) {
            self.script.lock().unwrap().extend(script);
        }
        fn left(&self) -> usize {
            self.script.lock().unwrap().len()
        }
    }

    impl disney_play::Net for FakeNet {
        fn send(&self, req: &Request) -> Result<(u16, Vec<u8>)> {
            self.seen.lock().unwrap().push(req.url.clone());
            let (want, status, body) = self.script.lock().unwrap().pop_front().unwrap_or(("(none)", 500, Vec::new()));
            assert!(req.url.contains(want), "unexpected request {} (want {want})", req.url);
            Ok((status, body))
        }
    }

    /// The fixture playlists in place of `hls::open` (no request).
    fn playlists() -> disney_open::Playlists {
        Arc::new(|url: &str| {
            assert_eq!(url, MASTER);
            let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
            let m = hls::parse_master(&text(fixture!("play_master.m3u8")), url)?;
            let selection = hls::select(&m, disney_play::MAX_RESOLUTION)?;
            let v = hls::parse_media(&text(fixture!("play_video.m3u8")), &selection.video.uri)?;
            Ok(hls::Title { protection: hls::title_protection(&m, &[&v]), pssh: hls::widevine_pssh(&m, &[&v]), selection })
        })
    }

    /// A login data file with a token that does not need a refresh.
    fn login_file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("omniplay-m3-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("login.json");
        let t = Tokens { access: Secret::new(ACCESS), refresh: Secret::new(REFRESH), expires_at: unix_now() + 3600 };
        disney_auth::save_tokens(&path, &t).unwrap();
        path
    }

    fn connect_script() -> Vec<(&'static str, u16, Vec<u8>)> {
        vec![("/identity/login", 200, fixture!("play_login_page.html")), ("client-sdk-configs", 200, fixture!("play_sdk_config.json"))]
    }

    fn me(ads: bool) -> (&'static str, u16, Vec<u8>) {
        ("operationName=EntitledGraphMeQuery", 200, if ads { fixture!("play_me_ads.json") } else { fixture!("play_me_no_ads.json") })
    }

    /// `getPage` of the title (DEF-DSN-DEEPLINK): its playback action's deeplinkId.
    fn page() -> (&'static str, u16, Vec<u8>) {
        ("/page/entity-", 200, br#"{"data":{"page":{"actions":[{"type":"playback","deeplinkId":"d1"}]}}}"#.to_vec())
    }

    fn key() -> TitleKey {
        TitleKey::new(ServiceId::Disney, ENTITY)
    }

    fn open_err(opener: &Opener) -> String {
        match opener(&key()) {
            Ok(_) => panic!("opened"),
            Err(e) => e.to_string(),
        }
    }

    /// The opener: one connect (login page, SDK configuration), then the playback requests and
    /// the fixture playlists. The second playback reuses the account (no second connect).
    #[cfg_attr(windows, ignore = "Windows 版不支援 Disney+")]
    #[test]
    fn disney_opener_opens() {
        let net = FakeNet::new();
        let path = login_file("ok");
        let opener = disney_opener(DisneyAccount::new(net.clone(), path), 0, playlists());
        for first in [true, false] {
            if first {
                net.push(connect_script());
            }
            net.push(vec![me(false), page(), ("/deeplink?refId=d1&", 200, fixture!("play_deeplink.json")), ("/playback/ctr-regular", 200, fixture!("play_media_payload.json"))]);
            let o = opener(&key()).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(net.left(), 0);
            assert_eq!(o.source.name, ENTITY);
            assert!(o.source.video.url.ends_with("/play_video.m3u8"), "{}", o.source.video.url);
            assert!(!o.source.pssh.is_empty());
            assert_eq!(o.cfg.audio, vec!["English".to_string()]);
            assert!(!o.cfg.test_content);
        }
        let seen = net.seen.lock().unwrap().clone();
        assert_eq!(seen.iter().filter(|u| u.contains("/identity/login")).count(), 1, "{seen:?}");
        assert_eq!(seen.len(), 2 + 4 * 2);
    }

    /// UX-TRAILER-DSN: the trailer opener and the title opener share one account (one connect).
    /// The trailer: ad plan, then `mediaPayload` (no `getPage`, no `getDeeplink`); the encrypted
    /// source named `trailer`, the playback screen of a trailer. An ad plan: its message.
    #[cfg_attr(windows, ignore = "Windows 版不支援 Disney+")]
    #[test]
    fn disney_trailer_shares_the_account() {
        let net = FakeNet::new();
        let account = DisneyAccount::new(net.clone(), login_file("trailer"));
        let t = disney_trailer(account.clone(), 0, playlists());
        let opener = disney_opener(account, 0, playlists());
        net.push(connect_script());
        net.push(vec![me(false), ("/playback/ctr-regular", 200, fixture!("play_media_payload.json"))]);
        let o = t(&TitleKey::new(ServiceId::Disney, "RID-TRAILER-1"), &key()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(net.left(), 0);
        assert_eq!(o.source.name, "trailer");
        assert!(!o.source.pssh.is_empty());
        assert_eq!(o.cfg.title, "omniplay 預告");
        assert!(o.cfg.episodes.is_none() && !o.cfg.test_content);
        net.push(vec![me(false), page(), ("/deeplink?refId=d1&", 200, fixture!("play_deeplink.json")), ("/playback/ctr-regular", 200, fixture!("play_media_payload.json"))]);
        opener(&key()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(net.left(), 0);
        let seen = net.seen.lock().unwrap().clone();
        assert_eq!(seen.iter().filter(|u| u.contains("/identity/login")).count(), 1, "{seen:?}");
        net.push(vec![me(true)]);
        match t(&TitleKey::new(ServiceId::Disney, "RID-TRAILER-1"), &key()) {
            Ok(_) => panic!("opened"),
            Err(e) => assert_eq!(e.to_string(), PlayError::AdPlan.to_string()),
        }
        assert_eq!(net.left(), 0);
    }

    /// The 4 errors of lead decision 5: the `disney_play` message, no service name, no token.
    #[cfg_attr(windows, ignore = "Windows 版不支援 Disney+")]
    #[test]
    fn disney_opener_errors() {
        let quota = ("/playback/ctr-regular", 403, fixture!("play_error_quota.json"));
        let region = ("/playback/ctr-regular", 403, fixture!("play_error_region.json"));
        let deeplink = ("/deeplink", 200, fixture!("play_deeplink.json"));
        let cases = [
            ("ads", vec![me(true)], PlayError::AdPlan),
            ("quota", vec![me(false), page(), deeplink.clone(), quota], PlayError::Quota),
            ("region", vec![me(false), page(), deeplink.clone(), region], PlayError::Region),
            ("auth", vec![me(false), page(), ("/deeplink", 401, fixture!("play_error_auth.json"))], PlayError::Auth),
        ];
        let expired = CatalogError::NotLoggedIn("disney").to_string();
        for (name, script, want) in cases {
            let net = FakeNet::new();
            let opener = disney_opener(DisneyAccount::new(net.clone(), login_file(name)), 0, playlists());
            net.push(connect_script());
            net.push(script);
            let msg = open_err(&opener);
            // Login expired: the type for the re-login screen; the others: their message.
            let want = if want == PlayError::Auth { expired.clone() } else { want.to_string() };
            assert_eq!(msg, want, "{name}");
            assert_eq!(net.left(), 0, "{name}");
            for bad in ["Disney", ACCESS, REFRESH] {
                assert!(!msg.contains(bad), "{name}: {msg}");
            }
        }
        // Login expired: the message names the login command.
        assert!(PlayError::Auth.to_string().contains("omniplay login disney"));
        // No login data file: expired too, before any playback request.
        let net = FakeNet::new();
        let opener = disney_opener(DisneyAccount::new(net.clone(), std::env::temp_dir().join("omniplay-m3-none/login.json")), 0, playlists());
        net.push(connect_script());
        let e = opener(&key()).err().unwrap();
        assert_eq!(e.downcast_ref::<CatalogError>(), Some(&CatalogError::NotLoggedIn("disney")));
        assert_eq!(net.left(), 0);
    }

    /// A failed connect: the general message; the next playback connects again.
    #[cfg_attr(windows, ignore = "Windows 版不支援 Disney+")]
    #[test]
    fn disney_opener_connect_failure() {
        let net = FakeNet::new();
        let opener = disney_opener(DisneyAccount::new(net.clone(), login_file("connect")), 0, playlists());
        net.push(vec![("/identity/login", 503, Vec::new())]);
        assert_eq!(open_err(&opener), "無法連線到服務。請檢查網路後重新播放。");
        net.push(connect_script());
        net.push(vec![me(true)]);
        assert_eq!(open_err(&opener), PlayError::AdPlan.to_string());
        assert_eq!(net.left(), 0);
        // A key that is not a Disney+ page id: no request.
        let k = TitleKey::new(ServiceId::Disney, "season-1");
        assert!(opener(&k).is_err());
        assert_eq!(net.left(), 0);
    }

    /// `NFVIEW_FAKE_AUTH_EXPIRED`: service ids separated by commas; unknown ids and repeats are
    /// left out.
    #[test]
    fn fake_auth_expired_parse() {
        assert_eq!(parse_expired(""), Vec::<ServiceId>::new());
        assert_eq!(parse_expired("disney"), [ServiceId::Disney]);
        assert_eq!(parse_expired("netflix,disney"), [ServiceId::Netflix, ServiceId::Disney]);
        assert_eq!(parse_expired(" disney , hulu,,disney "), [ServiceId::Disney]);
        assert_eq!(parse_expired("Disney"), Vec::<ServiceId>::new());
        assert_eq!(parse_expired("appletv"), [ServiceId::AppleTv]);
    }

    /// The injection: every call is "not logged in", the inner source is not asked. A reload
    /// with the same modification time keeps it; after the time changed, the calls go through.
    #[test]
    fn fake_auth_expired_lifts_after_mtime_change() {
        let dir = std::env::temp_dir().join(format!("omniplay-m5-inject-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("login.json");
        std::fs::write(&file, b"{\"test\":true}").unwrap();
        let fixtures = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/browse");
        let mut f = FakeSource::load_disney(&fixtures).unwrap().unwrap();
        f.delay = Duration::ZERO;
        let g = AuthExpired::new(ServiceId::Disney, Arc::new(f), file.clone());
        assert_eq!(g.home(5, 5), Err(CatalogError::NotLoggedIn("disney")));
        assert_eq!(g.search("x", 0), Err(CatalogError::NotLoggedIn("disney")));
        // UX-DETAIL-SIMILAR: passed on behind the gate (the default would be an empty list).
        assert_eq!(g.detail_more("x"), Err(CatalogError::NotLoggedIn("disney")));
        assert!(g.profiles().is_err());
        g.lift_if_changed();
        assert_eq!(g.home(5, 5), Err(CatalogError::NotLoggedIn("disney")));
        let t = SystemTime::now() + Duration::from_secs(10);
        std::fs::File::options().write(true).open(&file).unwrap().set_modified(t).unwrap();
        // Not lifted before a reload.
        assert!(g.home(5, 5).is_err());
        g.lift_if_changed();
        assert!(g.home(5, 5).is_ok());
        // The login data file is not changed by the injection.
        assert_eq!(std::fs::read(&file).unwrap(), b"{\"test\":true}");
        // No file at the start, made later: a change too.
        let g = AuthExpired::new(ServiceId::Disney, Arc::new(FakeSource::load_disney(&fixtures).unwrap().unwrap()), dir.join("new.json"));
        std::fs::write(dir.join("new.json"), b"{}").unwrap();
        g.lift_if_changed();
        assert!(g.home(1, 1).is_ok());
    }

    /// UX-MYLIST-NF: `AuthExpired` passes `list_supported` and `set_in_list` on: the inner answer
    /// when the login is fine, "not logged in" behind the gate (the default would be an error of
    /// another kind).
    #[test]
    fn fake_auth_expired_passes_list() {
        let dir = std::env::temp_dir().join(format!("omniplay-mylist-inject-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let fixtures = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/browse");
        let mut f = FakeSource::load(&fixtures).unwrap();
        f.delay = Duration::ZERO;
        let g = AuthExpired::new(ServiceId::Netflix, Arc::new(f), dir.join("none.json"));
        assert!(g.list_supported(), "no request: also behind the gate");
        assert_eq!(g.set_in_list("1", true), Err(CatalogError::NotLoggedIn("netflix")));
        g.on.store(false, Ordering::SeqCst);
        assert!(g.set_in_list("no-such-title", true).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    static EXPIRED_CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    static NET_CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    static ON_CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    /// No login data file: not a `SiteError` (as `Cookies::load`).
    fn connect_expired() -> Result<Arc<NetflixLive>> {
        EXPIRED_CALLS.fetch_add(1, Ordering::SeqCst);
        bail!("no login data")
    }
    fn connect_net() -> Result<Arc<NetflixLive>> {
        NET_CALLS.fetch_add(1, Ordering::SeqCst);
        Err(msl::SiteError::Network("test".into()).into())
    }
    fn connect_on() -> Result<Arc<NetflixLive>> {
        ON_CALLS.fetch_add(1, Ordering::SeqCst);
        Err(msl::SiteError::NotLoggedIn("test".into()).into())
    }

    fn connect_no_file() -> Result<Arc<NetflixLive>> {
        // Same shape as `Cookies::load` with no cookies.json.
        Err(anyhow::Error::new(std::io::Error::from(std::io::ErrorKind::NotFound)).context("read cookies.json"))
    }
    fn connect_bad_json() -> Result<Arc<NetflixLive>> {
        Err(serde_json::from_slice::<serde_json::Value>(b"{").unwrap_err().into())
    }

    /// DEF-NF-NO-LOGIN-EXIT: no cookies.json is "not logged in"; a broken file is still an error.
    #[test]
    fn missing_cookies_file_is_not_logged_in() {
        let nf = NetflixLogin::start_with(true, connect_no_file).unwrap();
        assert!(matches!(&*nf.live.lock().unwrap(), Some(Err(CatalogError::NotLoggedIn("netflix")))));
        assert!(NetflixLogin::start_with(true, connect_bad_json).is_err());
    }

    /// Serializes the tests that call `NetflixLogin::reload` (it clears a global flag).
    static RELOAD_LOCK: Mutex<()> = Mutex::new(());

    /// TD-MSV-LAZY: Netflix removed at the start, no connect. Added back: the first call
    /// connects once; "not logged in" is kept (re-login screen, M5) until a reload.
    #[test]
    fn netflix_removed_no_connect_until_used() {
        let _g = RELOAD_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let n = || EXPIRED_CALLS.load(Ordering::SeqCst);
        let nf = NetflixLogin::start_with(false, connect_expired).unwrap();
        assert_eq!(n(), 0);
        assert!(nf.live.lock().unwrap().is_none());
        // Added back: the profile flow asks first.
        assert!(matches!(nf.profiles(), Err(ProfileError::Failed(CatalogError::NotLoggedIn("netflix")))));
        assert_eq!(n(), 1);
        assert_eq!(nf.home(5, 5).err(), Some(CatalogError::NotLoggedIn("netflix")));
        assert_eq!(n(), 1);
        // UX-NAV-MY: the pages need no login; the page gives the login error, no panic.
        assert_eq!(nf.pages(), [NavPage::Shows, NavPage::Movies, NavPage::New, NavPage::My, NavPage::Languages]);
        assert_eq!(nf.page(NavPage::My, 5, 5), Err(PageError::Failed(CatalogError::NotLoggedIn("netflix"))));
        assert_eq!(n(), 1);
        // UX-MYLIST-NF: passed on to the catalog (the default would be "not supported").
        assert!(nf.list_supported());
        assert_eq!(nf.set_in_list("1", true), Err(CatalogError::NotLoggedIn("netflix")));
        assert_eq!(n(), 1);
        nf.reload();
        assert_eq!(nf.home(5, 5).err(), Some(CatalogError::NotLoggedIn("netflix")));
        assert_eq!(n(), 2);
    }

    /// A login with test values (no request).
    fn fake_live() -> Arc<NetflixLive> {
        let cookies = Cookies::new("test".into(), "test".into(), None);
        let site = msl::shared(Site {
            esn: String::new(),
            build_identifier: String::new(),
            locale: String::new(),
            ui_version: String::new(),
            browser_version: String::new(),
            os_name: String::new(),
            os_version: String::new(),
            client_version: String::new(),
            auth_url: String::new(),
            api_url: String::new(),
            profile_guid: String::new(),
            ads_plan: false,
            catalog_diag: String::new(),
            pinot: None,
        });
        let catalog = Arc::new(Catalog::new(cookies.clone(), site.clone()));
        Arc::new(NetflixLive { cookies, site, catalog, msl: Mutex::new(None) })
    }

    type Renew = fn(&NetflixLogin);

    /// DEF-NF-STICKY-NETWORK: `drop_msl` and `reload` on a login that is "not logged in".
    const RENEW: [(&str, Renew); 2] = [("drop_msl", |nf| PlayLogin::drop_msl(nf)), ("reload", |nf| nf.reload())];

    /// A network error after `drop_msl` or `reload` is not kept: the first playback shows it (1
    /// connect), the next one connects again and has the login. The second playback is checked at
    /// `live` (the handshake after it is a request).
    #[test]
    fn netflix_network_error_after_drop_or_reload_is_not_kept() {
        static CONNECTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        fn connect() -> Result<Arc<NetflixLive>> {
            match CONNECTS.fetch_add(1, Ordering::SeqCst) {
                0 => Err(msl::SiteError::Network("test".into()).into()),
                _ => Ok(fake_live()),
            }
        }
        let _g = RELOAD_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let n = || CONNECTS.load(Ordering::SeqCst);
        for (name, renew) in RENEW {
            CONNECTS.store(0, Ordering::SeqCst);
            let mut nf = NetflixLogin::start_with(true, connect_no_file).unwrap();
            nf.connect = connect;
            nf.refresh = |_| panic!("a network error starts no background update");
            let nf = Arc::new(nf);
            renew(&nf);
            let e: browse::StartError = netflix_opener(nf.clone(), 0)(&TitleKey::new(ServiceId::Netflix, "1")).err().unwrap().into();
            assert_eq!((e.expired, e.msg.as_str(), n()), (false, NO_CONNECTION, 1), "{name}");
            assert!(nf.live().is_ok(), "{name}");
            assert_eq!(n(), 2, "{name}");
            // The login is kept.
            assert!(nf.live().is_ok(), "{name}");
            assert_eq!(n(), 2, "{name}");
        }
    }

    /// "Not logged in" after `drop_msl` or `reload` is kept: no more connects.
    #[test]
    fn netflix_not_logged_in_after_drop_or_reload_is_kept() {
        static CONNECTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        fn connect() -> Result<Arc<NetflixLive>> {
            CONNECTS.fetch_add(1, Ordering::SeqCst);
            Err(msl::SiteError::NotLoggedIn("test".into()).into())
        }
        let _g = RELOAD_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        for (name, renew) in RENEW {
            CONNECTS.store(0, Ordering::SeqCst);
            let mut nf = NetflixLogin::start_with(true, connect_no_file).unwrap();
            nf.connect = connect;
            renew(&nf);
            for _ in 0..3 {
                assert_eq!(nf.live().err(), Some(CatalogError::NotLoggedIn("netflix")), "{name}");
            }
            assert_eq!(CONNECTS.load(Ordering::SeqCst), 1, "{name}");
        }
    }

    /// REQ-MSV-084: the Netflix reload (a re-login) clears the once-per-expiry flag of the
    /// background update; it is the Netflix one, not the Disney+ one.
    #[test]
    fn netflix_reload_resets_the_refresh_flag() {
        // Own connect (no shared counter); `RELOAD_LOCK`: the flag is global, so the tests that
        // call `reload` run one at a time.
        fn connect_own() -> Result<Arc<NetflixLive>> {
            Err(msl::SiteError::NotLoggedIn("test".into()).into())
        }
        let _g = RELOAD_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let nf = NetflixLogin::start_with(false, connect_own).unwrap();
        netflix::mark_refresh_tried();
        assert!(netflix::refresh_tried());
        nf.reload();
        assert!(!netflix::refresh_tried());
    }

    /// DEF-NF-205000: `open_or_refresh` with a fake session (a number per handshake), opener and
    /// background update. `opens`: the result of each open ("expired", another error, or ok).
    /// Returns the result, the sessions the opens used, and the number of updates.
    fn refresh_case(tried: &AtomicBool, slot: &Mutex<Option<u32>>, update_ok: bool, opens: &[&str]) -> (Result<(u32, ())>, Vec<u32>, u32) {
        let (used, updates, made) = (Mutex::new(Vec::new()), std::cell::Cell::new(0), std::cell::Cell::new(slot.lock().unwrap().unwrap_or(0)));
        let r = open_or_refresh(
            || {
                Ok(*slot.lock().unwrap().get_or_insert_with(|| {
                    made.set(made.get() + 1);
                    made.get()
                }))
            },
            |s| {
                let mut u = used.lock().unwrap();
                u.push(*s);
                match opens[u.len() - 1] {
                    "ok" => Ok(()),
                    m => Err(netflix::OpenError { detail: anyhow!("detail"), message: if m == "expired" { netflix::LOGIN_EXPIRED } else { "other" }, expired: m == "expired" }),
                }
            },
            || {
                netflix::once(tried, || {
                    updates.set(updates.get() + 1);
                    if update_ok {
                        *slot.lock().unwrap() = None;
                    }
                    update_ok
                })
            },
        );
        (r, used.into_inner().unwrap(), updates.get())
    }

    #[test]
    fn expired_play_refreshes_once_and_opens_again() {
        let not_logged_in = |r: Result<(u32, ())>| r.unwrap_err().downcast_ref::<CatalogError>() == Some(&CatalogError::NotLoggedIn("netflix"));
        // Updated: a new handshake (session 2), 1 more open.
        let (tried, slot) = (AtomicBool::new(false), Mutex::new(None));
        let (r, used, n) = refresh_case(&tried, &slot, true, &["expired", "ok"]);
        assert_eq!((r.unwrap().0, used, n), (2, vec![1, 2], 1));
        // Expired again in the same run: no second update.
        let (r, used, n) = refresh_case(&tried, &slot, true, &["expired"]);
        assert!(not_logged_in(r));
        assert_eq!((used, n), (vec![2], 0));
        // The update failed: no second open.
        let (r, used, n) = refresh_case(&AtomicBool::new(false), &Mutex::new(None), false, &["expired"]);
        assert!(not_logged_in(r));
        assert_eq!((used, n), (vec![1], 1));
        // The second open fails: no third one.
        let (r, used, n) = refresh_case(&AtomicBool::new(false), &Mutex::new(None), true, &["expired", "expired"]);
        assert!(not_logged_in(r));
        assert_eq!((used, n), (vec![1, 2], 1));
        let (r, used, _) = refresh_case(&AtomicBool::new(false), &Mutex::new(None), true, &["expired", "other"]);
        assert_eq!((r.unwrap_err().to_string(), used), ("other".to_string(), vec![1, 2]));
        // Another error: its message, no update.
        let (r, used, n) = refresh_case(&AtomicBool::new(false), &Mutex::new(None), true, &["other"]);
        assert_eq!((r.unwrap_err().to_string(), used, n), ("other".to_string(), vec![1], 0));
    }

    /// DEF-NF-MIDPLAY-RELOGIN 4a: the steps `netflix_opener` runs (`open_with`), with a login that
    /// counts its calls.
    #[derive(Default)]
    struct CountLogin {
        sessions: std::cell::Cell<u32>,
        refreshes: std::cell::Cell<u32>,
        drops: std::cell::Cell<u32>,
        refresh_ok: bool,
        /// The first `session` says "not logged in" (`live_msl` without a login).
        no_login: bool,
    }

    impl PlayLogin for CountLogin {
        type Session = u32;
        fn session(&self) -> Result<u32> {
            self.sessions.set(self.sessions.get() + 1);
            if self.no_login && self.drops.get() == 0 {
                return Err(CatalogError::NotLoggedIn("netflix").into());
            }
            Ok(self.sessions.get())
        }
        fn background_refresh(&self) -> bool {
            self.refreshes.set(self.refreshes.get() + 1);
            self.refresh_ok
        }
        fn drop_msl(&self) {
            self.drops.set(self.drops.get() + 1);
        }
    }

    #[test]
    fn opener_updates_drops_the_session_and_opens_once_more() {
        for (no_login, refresh_ok) in [(false, true), (false, false), (true, true), (true, false)] {
            let l = CountLogin { no_login, refresh_ok, ..Default::default() };
            let opens = std::cell::Cell::new(0);
            let r = open_with(&l, |s| {
                opens.set(opens.get() + 1);
                if *s == 1 { Err(netflix::OpenError { detail: anyhow!("detail"), message: netflix::LOGIN_EXPIRED, expired: true }) } else { Ok(()) }
            });
            let ok = u32::from(refresh_ok);
            assert_eq!((l.refreshes.get(), l.drops.get(), l.sessions.get()), (1, ok, 1 + ok), "{no_login} {refresh_ok}");
            assert_eq!(opens.get(), u32::from(!no_login) + ok);
            match r {
                Ok((s, ())) => assert!(refresh_ok && s == 2),
                Err(e) => assert!(!refresh_ok && e.downcast_ref::<CatalogError>() == Some(&CatalogError::NotLoggedIn("netflix"))),
            }
        }
    }

    /// 4a: the real opener without a login: `NotLoggedIn` (the re-login screen), after 1 background
    /// update; the update worked: 1 new connect, no second update. The connect and the update are
    /// fake: no login data, no request.
    #[test]
    fn netflix_opener_without_a_login_updates_once() {
        static CONNECTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        static UPDATES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        fn connect_none() -> Result<Arc<NetflixLive>> {
            CONNECTS.fetch_add(1, Ordering::SeqCst);
            Err(msl::SiteError::NotLoggedIn("test".into()).into())
        }
        fn update(c: Option<&Cookies>, ok: bool) -> bool {
            assert!(c.is_none());
            UPDATES.fetch_add(1, Ordering::SeqCst);
            ok
        }
        let cases: [(Refresh, usize); 2] = [(|c| update(c, false), 1), (|c| update(c, true), 2)];
        for (refresh, connects) in cases {
            CONNECTS.store(0, Ordering::SeqCst);
            UPDATES.store(0, Ordering::SeqCst);
            let mut nf = NetflixLogin::start_with(true, connect_none).unwrap();
            nf.refresh = refresh;
            let e = netflix_opener(Arc::new(nf), 0)(&TitleKey::new(ServiceId::Netflix, "1")).err().unwrap();
            assert_eq!(e.downcast_ref::<CatalogError>(), Some(&CatalogError::NotLoggedIn("netflix")));
            assert_eq!((UPDATES.load(Ordering::SeqCst), CONNECTS.load(Ordering::SeqCst)), (1, connects));
        }
    }

    /// Lead, PR #1068: a network error of the login is not an expired login: no background update,
    /// no re-login screen (`StartError::expired`). HTTP 401 is one.
    #[test]
    fn netflix_opener_network_error_is_not_an_expired_login() {
        static UPDATES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        fn update(_: Option<&Cookies>) -> bool {
            UPDATES.fetch_add(1, Ordering::SeqCst);
            false
        }
        fn other(m: &str) -> Result<Arc<NetflixLive>> {
            Err(msl::SiteError::Other(format!("site request: https://example.invalid/browse: status code {m}")).into())
        }
        let cases: [(Connect, bool); 3] = [(|| Err(msl::SiteError::Network("site request timed out".into()).into()), false), (|| other("503"), false), (|| other("401"), true)];
        for (i, (connect, expired)) in cases.into_iter().enumerate() {
            UPDATES.store(0, Ordering::SeqCst);
            let mut nf = NetflixLogin::start_with(false, connect).unwrap();
            nf.refresh = update;
            let e: browse::StartError = netflix_opener(Arc::new(nf), 0)(&TitleKey::new(ServiceId::Netflix, "1")).err().unwrap().into();
            assert_eq!((e.expired, UPDATES.load(Ordering::SeqCst)), (expired, usize::from(expired)), "case {i}");
            assert!(expired || e.msg == NO_CONNECTION, "{}", e.msg);
        }
    }

    /// A network failure at the first use stays not started: the next call connects again.
    #[test]
    fn netflix_first_use_network_failure_retries() {
        let n = || NET_CALLS.load(Ordering::SeqCst);
        let nf = NetflixLogin::start_with(false, connect_net).unwrap();
        assert_eq!(n(), 0);
        assert_eq!(nf.pages(), [NavPage::Shows, NavPage::Movies, NavPage::New, NavPage::My, NavPage::Languages], "UX-NAV-MY: no connect for the pages");
        assert_eq!(n(), 0);
        assert_eq!(nf.home(5, 5).err(), Some(CatalogError::Network));
        assert_eq!(n(), 1);
        assert_eq!(nf.search("x", 0).err(), Some(CatalogError::Network));
        assert_eq!(n(), 2);
        // UX-DETAIL-SIMILAR: passed on to the catalog (the default would be an empty list).
        assert_eq!(nf.detail_more("1").err(), Some(CatalogError::Network));
        assert_eq!(n(), 3);
    }

    /// Netflix in: connect at the start, as before (not logged in is a state).
    #[test]
    fn netflix_enabled_connects_at_start() {
        let nf = NetflixLogin::start_with(true, connect_on).unwrap();
        assert_eq!(ON_CALLS.load(Ordering::SeqCst), 1);
        assert_eq!(nf.home(5, 5).err(), Some(CatalogError::NotLoggedIn("netflix")));
        assert_eq!(ON_CALLS.load(Ordering::SeqCst), 1);
        // Other errors end the program.
        assert!(NetflixLogin::start_with(true, || Err(msl::SiteError::Network("test".into()).into())).is_err());
    }

    /// UX-NAV-DSN lead decision 1: the pages of Disney+ come without making the catalog (no
    /// request, no login data file read).
    #[test]
    fn disney_lazy_pages_make_no_catalog() {
        let lazy = DisneyLazy::new(PathBuf::from("/nonexistent/omniplay-test/login.json"), Arc::new(BrowseProfile::default()));
        assert_eq!(lazy.pages(), [NavPage::Shows, NavPage::Movies, NavPage::My]);
        assert!(lazy.catalog.lock().unwrap().is_none());
    }

    /// DEF-DSN-WIN-ENTRY: on Windows each catalog request of the section answers "not
    /// supported"; no catalog is made (no request).
    #[cfg(windows)]
    #[test]
    fn windows_disney_section_is_not_supported() {
        let lazy = DisneyLazy::new(PathBuf::from("no-such-login.json"), Arc::default());
        let want = CatalogError::Api("Windows 版還不支援 Disney+".into());
        assert_eq!(lazy.home(1, 1).err(), Some(want.clone()));
        assert_eq!(lazy.search("x", 0).err(), Some(want.clone()));
        assert_eq!(lazy.page(NavPage::Shows, 1, 1).err(), Some(PageError::Failed(want)));
        assert!(lazy.catalog.lock().unwrap().is_none());
    }
}
