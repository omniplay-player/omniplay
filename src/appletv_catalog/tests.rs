//! Apple TV catalog tests with a local HTTP server. All values are made up.
use super::*;
use crate::appletv_auth::testutil::{account_tw, header, jwt, now, Server, NOW, PAGE};
use crate::appletv_web::PARAMS;
use crate::browse::{Loader, Model, Sources};
use crate::browse_relogin::{Auth, Auths};
use serde_json::json;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

const ATV: ServiceId = ServiceId::AppleTv;
const USER: &str = "fake-user-token";
const FRESH: &str = "fake-fresh-token";

// ---------------------------------------------------------------- fake service

/// The home page of region `sf`: each parameter has the value `val-<name>`, `sf` its own.
fn page(sf: &str) -> String {
    let mut p: serde_json::Map<String, Value> = PARAMS.iter().map(|n| (n.to_string(), json!(format!("val-{n}")))).collect();
    p.insert("sf".into(), json!(sf));
    format!("<html><script type=\"application/json\">{}</script></html>", json!([{"data": {"params": p}}]))
}

fn item(id: &str, kind: &str, title: &str) -> Value {
    json!({"id": id, "type": kind, "title": title, "images": {
        "contentLogo": {"url": "https://img.example/logo/{w}x{h}.{f}", "width": 4320, "height": 1300},
        "background": {"url": "https://img.example/back/{w}x{h}.{f}", "width": 3840, "height": 2160},
        "coverArt": {"url": "https://img.example/c43/{w}x{h}.{f}", "width": 4320, "height": 3240},
        "coverArt16X9": {"url": format!("https://img.example/{id}/{{w}}x{{h}}{{c}}.{{f}}"), "width": 3840, "height": 2160},
    }})
}

/// A home of 4 shelves for `who`; the third one has no title.
fn home(who: &str) -> String {
    let t = |s: &str| format!("{who} {s}");
    json!({"data": {"canvas": {"shelves": [
        {"id": "s.z", "title": "Zeta", "displayType": "cardLockup", "items": [item("umc.cmc.3", "Movie", &t("three")), item("umc.cmc.1", "Show", &t("one"))]},
        {"id": "s.a", "title": "Alpha", "items": [item("umc.cmc.2", "Show", &t("two"))]},
        {"id": "s.e", "title": "Empty", "items": []},
        {"title": "Last", "items": [{"id": "tvs.x", "type": "Brand", "title": t("four")}, {"id": "no-title"}]},
    ]}}})
    .to_string()
}

/// The service: regions `tw` and `jp`, `/` gives `us`. A request with the user token gets the
/// home of the account, another one that of a guest. `account`: the `me/account` answer.
fn serve(account: impl Fn(&str) -> (u16, String) + Send + Sync + 'static) -> Server {
    Server::new(move |path, head| match path.split('?').next().unwrap() {
        // The token search reads `/` too (`appletv_auth`), so this page has both.
        "/" => (200, format!("{PAGE}{}", page("143441"))),
        "/assets/a.js" => (200, "let a=1;".into()),
        "/assets/b.js" => (200, format!("t=\"{}\"", jwt(NOW + 100))),
        "/v1/me/account" => account(head),
        "/tw" => (200, page("143470")),
        "/jp" => (200, page("143462")),
        HOME => (200, home(if header(head, "media-user-token").is_some() { "account" } else { "guest" })),
        _ => (404, String::new()),
    })
}

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn dir(tag: &str) -> Dir {
    let d = std::env::temp_dir().join(format!("omniplay-atvcat-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    Dir(d)
}

fn login(d: &Path, token: &str) {
    std::fs::write(d.join("cookies.json"), json!({"media-user-token": token, "geo": "login-geo"}).to_string()).unwrap();
}

fn set_region(d: &Path, r: &str) {
    std::fs::write(d.join("services.json"), json!({"appletv": {"region": r}}).to_string()).unwrap();
}

fn catalog(s: &Server, d: &Path, refresh: Refresh) -> AppleCatalog {
    AppleCatalog::new(Url::parse(&s.base).unwrap(), Client::for_test(&s.base, now), d.to_path_buf(), d.join("services.json"), refresh)
}

fn no_refresh() -> Refresh {
    Box::new(|| panic!("no background update expected"))
}

fn titles(h: &Home) -> Vec<(&str, Vec<&str>)> {
    h.rows.iter().map(|r| (r.name.as_str(), r.items.iter().map(|t| t.title.as_str()).collect())).collect()
}

// ---------------------------------------------------------------- home

/// REQ-ATV-040: the rows, their order and the titles are those of the answer.
#[test]
fn home_is_the_answer_of_the_service() {
    let (s, d) = (serve(|_| account_tw()), dir("home"));
    login(&d.0, USER);
    let c = catalog(&s, &d.0, no_refresh());
    let h = c.home(20, 1).unwrap();
    assert_eq!(titles(&h), [("Zeta", vec!["account three", "account one"]), ("Alpha", vec!["account two"]), ("Last", vec!["account four"])]);
    assert_eq!(h.rows.iter().map(|r| r.rank).collect::<Vec<_>>(), [0, 1, 3]);
    assert_eq!(h.rows[0].items.iter().map(|t| t.kind).collect::<Vec<_>>(), [Kind::Movie, Kind::Show]);
    let p = h.rows[0].items[0].poster.clone().unwrap();
    assert_eq!((p.url.as_str(), p.width, p.height), ("https://img.example/umc.cmc.3/665x374.jpg", 665, 374));
    assert_eq!(h.rows[2].items[0].poster, None);
    // Everything of a row came with the home: no more pages and no more requests.
    let n = s.seen.lock().unwrap().len();
    let RowOutcome::Page(p) = c.row_op(&h.rows[0], 1, 20, 20).unwrap() else { panic!() };
    assert_eq!((p.items.len(), p.next), (1, None));
    assert_eq!(c.details("umc.cmc.2").unwrap().title, "account two");
    assert_eq!(s.seen.lock().unwrap().len(), n);
}

/// REQ-ATV-010, 003: the parameters of the page of the account's region; tokens and cookie.
#[test]
fn requests_with_a_login() {
    let (s, d) = (serve(|_| account_tw()), dir("requests"));
    login(&d.0, USER);
    // The set region is only for the time without a login.
    set_region(&d.0, "jp");
    catalog(&s, &d.0, no_refresh()).home(20, 20).unwrap();
    assert!(s.requests("/jp").is_empty());
    let (page, api) = (&s.requests("GET /tw ")[0], &s.requests(HOME)[0]);
    let query = api.lines().next().unwrap();
    for n in PARAMS {
        let v = if n == "sf" { "143470".into() } else { format!("val-{n}") };
        assert!(query.contains(&format!("{n}={v}")), "{n}");
    }
    let cookie = Some("media-user-token=fake-user-token; geo=login-geo");
    assert_eq!((header(page, "cookie"), header(api, "cookie")), (cookie, cookie));
    assert!(header(page, "authorization").is_none() && header(page, "media-user-token").is_none());
    assert_eq!(header(api, "authorization"), Some(format!("Bearer {}", jwt(NOW + 100)).as_str()));
    assert_eq!(header(api, "media-user-token"), Some(USER));
    assert!(header(api, "origin").is_none());
}

/// REQ-ATV-011 (a): no region of the account: an error, no page and no home request, no `US`.
#[test]
fn no_region_is_an_error() {
    let (s, d) = (serve(|_| (500, String::new())), dir("noregion"));
    login(&d.0, USER);
    let e = catalog(&s, &d.0, no_refresh()).home(20, 20).unwrap_err().to_string();
    assert!(e.contains("讀不到帳號的地區"), "{e}");
    assert!(s.requests("/tw").is_empty() && s.requests(HOME).is_empty());
}

/// REQ-ATV-010: a page of another region is not used.
#[test]
fn redirect_to_another_region_stops() {
    let d = dir("redirect");
    set_region(&d.0, "tw");
    let s = Server::new(|path, _| if path == "/tw" { (302, "/us".into()) } else { (200, page("1")) });
    let e = catalog(&s, &d.0, no_refresh()).home(20, 20).unwrap_err().to_string();
    assert!(e.contains("another region"), "{e}");
    assert_eq!(s.seen.lock().unwrap().len(), 1);
}

#[test]
fn unknown_answers_are_errors() {
    for v in [json!({}), json!({"data": {"canvas": {}}})] {
        assert!(matches!(rows(&v, 1), Err(CatalogError::Parse(_))));
    }
    // A picture without a size, not a template.
    let p = poster(&json!({"x": {"url": "https://img.example/a.png"}})).unwrap();
    assert_eq!((p.url.as_str(), p.width, p.height), ("https://img.example/a.png", 665, 374));
    assert_eq!(poster(&json!({"x": {}})), None);
}

// ---------------------------------------------------------------- without a login

/// REQ-ATV-011 (c): the pasted URL, then the set region, then the service's own page.
#[test]
fn guest_region_order() {
    let url = Url::parse("https://tv.apple.com/FR/show/a/umc.cmc.1abc").unwrap();
    assert_eq!(guest_region(Some(&url), Some("jp".into())).as_deref(), Some("fr"));
    assert_eq!(guest_region(None, Some("jp".into())).as_deref(), Some("jp"));
    let other = Url::parse("https://tv.apple.com/").unwrap();
    assert_eq!(guest_region(Some(&other), Some("jp".into())).as_deref(), Some("jp"));
    assert_eq!(guest_region(None, None), None);
}

/// REQ-ATV-011 (c): the catalog without a login; no token, no cookie, no account request.
#[test]
fn guest_requests() {
    let (s, d) = (serve(|_| account_tw()), dir("guest"));
    let c = catalog(&s, &d.0, no_refresh());
    assert!(!c.wanted());
    assert_eq!(titles(&c.home(20, 20).unwrap())[1], ("Alpha", vec!["guest two"]));
    assert!(s.requests(HOME)[0].contains("sf=143441"), "the region of the service's page");
    set_region(&d.0, "JP");
    assert!(c.wanted());
    c.home(20, 20).unwrap();
    assert!(s.requests(HOME)[1].contains("sf=143462"), "the set region");
    let seen = s.seen.lock().unwrap();
    assert_eq!(seen.len(), 4);
    for q in seen.iter() {
        for n in ["cookie", "authorization", "media-user-token"] {
            assert!(header(q, n).is_none(), "{n}");
        }
    }
}

/// REQ-ATV-011 (4): what was seen without a login is not shown after it.
#[test]
fn login_drops_the_guest_home() {
    let (s, d) = (serve(|_| account_tw()), dir("drop"));
    set_region(&d.0, "jp");
    let c = catalog(&s, &d.0, no_refresh());
    let guest = c.home(20, 20).unwrap();
    assert!(c.details("umc.cmc.1").is_ok());
    login(&d.0, USER);
    assert!(c.details("umc.cmc.1").is_err());
    assert_eq!(c.row_op(&guest.rows[0], 0, 20, 20), Err(CatalogError::StaleRow));
    let h = c.home(20, 20).unwrap();
    assert!(h.rows.iter().flat_map(|r| &r.items).all(|t| t.title.starts_with("account ")));
    assert!(h.generation > guest.generation);
    assert!(s.requests(HOME)[1].contains("sf=143470"), "the region of the account");
    // The re-login screen does the same with `reload`.
    c.reload();
    assert!(c.details("umc.cmc.1").is_err());
}

/// REQ-ATV-011 (d): a login while the guest home loads: the answer is that of the account.
#[test]
fn login_during_the_guest_home() {
    let d = dir("race");
    set_region(&d.0, "jp");
    let at = d.0.clone();
    let s = Server::new(move |path, head| match path.split('?').next().unwrap() {
        "/" => (200, PAGE.into()),
        "/assets/b.js" => (200, format!("t=\"{}\"", jwt(NOW + 100))),
        "/v1/me/account" => account_tw(),
        "/tw" | "/jp" => (200, page("1")),
        HOME if header(head, "media-user-token").is_some() => (200, home("account")),
        HOME => {
            login(&at, USER);
            (200, home("guest"))
        }
        _ => (404, String::new()),
    });
    let h = catalog(&s, &d.0, no_refresh()).home(20, 20).unwrap();
    assert_eq!(h.rows[1].items[0].title, "account two");
}

// ---------------------------------------------------------------- expired login

/// Runs the requests of the model until none is left.
fn settle(m: &mut Model, l: &mut Loader) {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        m.submit_jobs(l, Instant::now());
        for done in l.poll() {
            m.apply(done, Instant::now());
        }
        if l.idle() && m.out.is_empty() {
            return;
        }
        assert!(Instant::now() < end, "requests do not end");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// REQ-ATV-004 (b), (4): the update failed: the expired bar, then the re-login screen. After a
/// login there, the home shows.
#[test]
fn failed_update_shows_the_expired_login() {
    let d = dir("expired");
    login(&d.0, USER);
    let ok = Arc::new(AtomicBool::new(false));
    let good = ok.clone();
    let s = serve(move |_| if good.load(Ordering::SeqCst) { account_tw() } else { (401, String::new()) });
    let updates = Arc::new(AtomicUsize::new(0));
    let n = updates.clone();
    let c = Arc::new(catalog(&s, &d.0, Box::new(move || {
        n.fetch_add(1, Ordering::SeqCst);
        anyhow::bail!("no update")
    })));
    let mut l = Loader::new(Sources::from([(ATV, c.clone() as Arc<dyn Source>)]), Arc::new(|| {}));
    let r = c.clone();
    l.set_auth(Auths::from([(ATV, Auth { file: c.login_file(), reload: Arc::new(move || r.reload()), cache_dir: Arc::new(|| None) })]));
    let mut m = Model::new(&[ATV], Instant::now());
    settle(&mut m, &mut l);
    assert!(m.expired(ATV).is_some());
    assert_eq!(updates.load(Ordering::SeqCst), 1);
    assert!(s.requests(HOME).is_empty());
    assert_eq!(crate::browse_relogin::expired_lines(ATV)[0], "Apple TV 登入已失效。背景更新失敗。");

    m.open_relogin(ATV, None, Instant::now());
    assert_eq!(m.relogin.as_ref().unwrap().service, ATV);
    ok.store(true, Ordering::SeqCst);
    login(&d.0, FRESH);
    m.relogin_check("test", Instant::now());
    settle(&mut m, &mut l);
    assert!(m.relogin.is_none() && m.expired(ATV).is_none());
    assert_eq!(m.home.rows.iter().map(|r| r.row.name.as_str()).collect::<Vec<_>>(), ["Zeta", "Alpha", "Last"]);
}

/// REQ-ATV-004: the update worked: the home comes with the new login, no expired state.
#[test]
fn update_then_home() {
    let d = dir("update");
    login(&d.0, USER);
    let s = serve(|head| if header(head, "media-user-token") == Some(FRESH) { account_tw() } else { (401, String::new()) });
    let at = d.0.clone();
    let c = catalog(&s, &d.0, Box::new(move || {
        login(&at, FRESH);
        Ok(Secret::new(FRESH))
    }));
    assert_eq!(c.home(20, 20).unwrap().rows.len(), 3);
    assert_eq!(header(&s.requests(HOME)[0], "media-user-token"), Some(FRESH));
}
