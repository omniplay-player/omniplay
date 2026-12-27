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

/// A card with the picture names of the real answer. The logo has the form of the cards.
fn item(id: &str, kind: &str, title: &str) -> Value {
    json!({"id": id, "type": kind, "title": title, "images": {
        "contentLogo": logo(),
        "posterArt": {"url": "https://img.example/p23/{w}x{h}{c}.{f}", "width": 2000, "height": 3000},
        "shelfImageBackground": {"url": format!("https://img.example/{id}/{{w}}x{{h}}{{c}}.{{f}}"), "width": 3840, "height": 2160},
        "transitionImage": {"url": "https://img.example/t43/{w}x{h}{c}.{f}", "width": 4320, "height": 3240},
    }})
}

fn logo() -> Value {
    json!({"url": "https://img.example/logo/{w}x{h}.{f}", "width": 3840, "height": 2160})
}

/// A home of 4 shelves for `who`: the third one has no card, the last one has no id, and 1 of its
/// items has no title.
fn home(who: &str) -> String {
    let t = |s: &str| format!("{who} {s}");
    json!({"data": {"canvas": {"shelves": [
        {"id": "s.z", "header": {"title": "Zeta"}, "displayType": "cardLockup", "items": [item("umc.cmc.3", "Movie", &t("three")), item("umc.cmc.1", "Show", &t("one"))]},
        {"id": "s.a", "header": {"title": "Alpha"}, "items": [item("umc.cmc.2", "Show", &t("two"))]},
        {"id": "s.e", "header": {"title": "Empty"}, "items": []},
        {"header": {"title": "Last"}, "items": [{"id": "tvs.x", "type": "Brand", "title": t("four")}, {"id": "no-title"}]},
    ]}}})
    .to_string()
}

/// A search answer of 2 shelves: 1 title is in both, 1 item is a person. The movie has a link.
fn search_answer() -> String {
    let found = |id: &str, kind: &str, title: &str| {
        let mut v = item(id, kind, title);
        v["playbackModes"] = json!(["Mono"]);
        v["releaseDate"] = json!(1_577_836_800_000u64);
        v
    };
    let mut movie = found("umc.cmc.3", "Movie", "Found movie");
    movie["url"] = json!("https://tv.example/tw/movie/a/umc.cmc.3?ctx_agid=77b");
    json!({"data": {"canvas": {"shelves": [
        {"id": "s.top", "displayType": "cardLockup", "items": [found("umc.cmc.1", "Show", "Found show"), movie, {"id": "umc.cpc.1", "type": "Person", "title": "Somebody"}]},
        {"id": "s.more", "displayType": "cardLockup", "items": [found("umc.cmc.1", "Show", "Found show"), found("umc.cmc.55", "Episode", "Found episode")]},
    ]}}})
    .to_string()
}

/// A `playables` entry with the playlist `<hls>/<file>`.
fn entry(hls: &str, file: &str) -> Value {
    json!({"assets": {
        "hlsUrl": format!("{hls}/{file}?id=SECRETQUERY&cc=TW"),
        "wideVineCertificateUrl": format!("{hls}/cert"),
        "fpsKeyServerUrl": format!("{hls}/fps"),
        "fpsKeyServerQueryParameters": {"adamId": "1", "svcId": "2", "isExternal": true},
    }})
}

/// `entry` that names title `id`.
fn entry_of(hls: &str, file: &str, id: &str) -> Value {
    let mut e = entry(hls, file);
    e["canonicalId"] = json!(id);
    e
}

/// Movie `umc.cmc.3`. The first entries are of another channel and of another title.
fn movie_answer(hls: &str, who: &str) -> String {
    json!({"data": {
        "content": {"id": "umc.cmc.3", "type": "Movie", "title": format!("{who} three"), "description": "About three", "releaseDate": 1_577_836_800_000u64, "duration": 5400,
            "rating": {"displayName": "12+"}, "genres": [{"name": "Drama"}]},
        "playables": {"a.other:1": entry(hls, "wrong-channel.m3u8"), "tvs.sbd.4000:A:1": entry_of(hls, "wrong-title.m3u8", "umc.cmc.9"), "tvs.sbd.4000:X:1": entry(hls, "movie.m3u8")},
    }})
    .to_string()
}

/// Show `umc.cmc.1`: season 1 with 2 episodes, season 2 with 1, season 3 not in the list.
fn episodes_answer(hls: &str) -> String {
    let ep = |id: &str, s: u32, n: u32, more: Value| {
        let mut e = json!({"id": id, "type": "Episode", "title": format!("Name {s}.{n}"), "seasonNumber": s, "episodeNumber": n, "duration": 60 * n, "showId": "umc.cmc.1"});
        e.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        e
    };
    json!({"data": {
        "seasonSummaries": [{"seasonNumber": 1, "title": "Part One", "episodeCount": 2}, {"seasonNumber": 2, "episodeCount": 1}, {"seasonNumber": 3, "episodeCount": 4}],
        "episodes": [
            ep("umc.cmc.11", 1, 1, json!({"playables": ["tvs.sbd.4000:E:11"]})),
            ep("umc.cmc.12", 1, 2, json!({"description": "About 1.2"})),
            ep("umc.cmc.21", 2, 1, json!({})),
        ],
        "playables": {
            "tvs.sbd.4000:E:11": entry(hls, "e11.m3u8"),
            "tvs.sbd.4000:E:12": entry_of(hls, "e12.m3u8", "umc.cmc.12"),
            "tvs.sbd.4000:E:99": entry_of(hls, "e99.m3u8", "umc.cmc.99"),
        },
    }})
    .to_string()
}

/// The service: regions `tw` and `jp`, `/` gives `us`. A request with the user token gets the
/// home of the account, another one that of a guest. `account`: the `me/account` answer.
fn serve(account: impl Fn(&str) -> (u16, String) + Send + Sync + 'static) -> Server {
    serve_with("http://127.0.0.1:1".into(), account)
}

/// `serve` with the playlists on the server `hls`.
fn serve_with(hls: String, account: impl Fn(&str) -> (u16, String) + Send + Sync + 'static) -> Server {
    let who = |head: &str| if header(head, "media-user-token").is_some() { "account" } else { "guest" };
    Server::new(move |path, head| match path.split('?').next().unwrap() {
        "/api/uts/v3/movies/umc.cmc.3" => (200, movie_answer(&hls, who(head))),
        "/api/uts/v3/shows/umc.cmc.1" => (200, json!({"data": {"content": {"id": "umc.cmc.1", "title": format!("{} one", who(head))}}}).to_string()),
        "/api/uts/v3/shows/umc.cmc.1/episodes" => (200, episodes_answer(&hls)),
        // The token search reads `/` too (`appletv_auth`), so this page has both.
        "/" => (200, format!("{PAGE}{}", page("143441"))),
        "/assets/a.js" => (200, "let a=1;".into()),
        "/assets/b.js" => (200, format!("t=\"{}\"", jwt(NOW + 100))),
        "/v1/me/account" => account(head),
        "/tw" => (200, page("143470") + r#"<a href="/tw/movie/a/umc.cmc.3?x=1&amp;ctx_agid=123456a7">"#),
        "/jp" => (200, page("143462")),
        HOME => (200, home(who(head))),
        SEARCH => (200, search_answer()),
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

/// REQ-ATV-040 (a): the name is `header.title`; the `title` of the shelf only without it.
#[test]
fn row_names() {
    let shelf = |mut s: Value| {
        s["items"] = json!([item("umc.cmc.1", "Show", "one")]);
        s
    };
    let v = json!({"data": {"canvas": {"shelves": [
        shelf(json!({"header": {"title": "Header"}})),
        shelf(json!({"header": {"title": "Header"}, "title": "Top"})),
        shelf(json!({"header": {}, "title": "Top"})),
        shelf(json!({})),
    ]}}});
    assert_eq!(rows(&v, 1).unwrap().iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Header", "Header", "Top", ""]);
}

/// REQ-ATV-040 (c): the logo of the title is never the picture of a card, even in the form
/// nearest to 16:9; a 4:3 picture is.
#[test]
fn logo_is_no_picture() {
    let url = |images: Value| poster(&images).map(|p| p.url);
    assert_eq!(url(item("a", "Movie", "A")["images"].take()).as_deref(), Some("https://img.example/a/665x374.jpg"));
    let t43 = json!({"url": "https://img.example/t43/{w}x{h}{c}.{f}", "width": 4320, "height": 3240});
    assert_eq!(url(json!({"contentLogo": logo(), "transitionImage": t43})).as_deref(), Some("https://img.example/t43/665x499.jpg"));
    let only = title(&json!({"id": "umc.cmc.1", "type": "Movie", "title": "one", "images": {"contentLogo": logo()}})).unwrap();
    assert_eq!(only.poster, None);
    // The background of the details: the picture of the card, else none.
    let logo_only = json!({"title": "one", "images": {"contentLogo": logo()}});
    let backdrop = |card: Option<TitleRef>| title_details("umc.cmc.1", Kind::Movie, &logo_only, card).unwrap().backdrop.map(|p| p.url);
    assert_eq!(backdrop(Some(only)), None);
    assert_eq!(backdrop(title(&item("a", "Movie", "A"))).as_deref(), Some("https://img.example/a/665x374.jpg"));
}

// ---------------------------------------------------------------- details and playback

/// REQ-ATV-041 (1): the seasons, the episodes and their names are those of the answer.
#[test]
fn show_seasons_and_episodes() {
    let (s, d) = (serve(|_| account_tw()), dir("show"));
    login(&d.0, USER);
    let c = catalog(&s, &d.0, no_refresh());
    c.home(20, 20).unwrap();
    let x = c.details("umc.cmc.1").unwrap();
    assert_eq!((x.kind, x.title.as_str()), (Kind::Show, "account one"));
    // Without a picture in the answer: the one of the card.
    assert!(x.backdrop.unwrap().url.contains("umc.cmc.1"));
    let seasons = c.seasons("umc.cmc.1").unwrap();
    assert_eq!(seasons.iter().map(|s| (s.number, s.short_name.as_str(), s.episode_count)).collect::<Vec<_>>(), [(1, "Part One", 2), (2, "", 1), (3, "", 4)]);
    let eps = |i: usize| c.episodes(&seasons[i].id, 0).map(|p| p.items.iter().map(|e| (e.id.clone(), e.number, e.title.clone(), e.runtime_s)).collect::<Vec<_>>());
    let ep = |id: &str, n: u32, t: &str| (id.to_string(), n, t.to_string(), Some(60 * n));
    assert_eq!(eps(0).unwrap(), [ep("umc.cmc.11", 1, "Name 1.1"), ep("umc.cmc.12", 2, "Name 1.2")]);
    assert_eq!(eps(1).unwrap(), [ep("umc.cmc.21", 1, "Name 2.1")]);
    assert!(eps(2).is_err());
    // 1 request for all seasons, with the parameters of the home page.
    let q = s.requests("/shows/umc.cmc.1/episodes");
    assert_eq!(q.len(), 1);
    for n in PARAMS.iter().map(|n| format!("{n}=")).chain(["includeSeasonSummary=true".into()]) {
        assert!(q[0].lines().next().unwrap().contains(&n), "{n}");
    }
    assert_eq!((header(&q[0], "media-user-token"), s.requests("GET /tw ").len()), (Some(USER), 1));
    // After a reload the season is read again.
    c.reload();
    assert_eq!(eps(1).unwrap().len(), 1);
    assert_eq!(s.requests("/shows/umc.cmc.1/episodes").len(), 2);
}

/// Id of episode `i` (from 0) of the show of the page tests: 10 episodes in each season.
fn ep_id(i: u32) -> String {
    format!("umc.cmc.e{i}")
}

/// An `episodes` answer with the episodes `list`, each with its entry, which plays `e<i>.m3u8`.
fn ep_answer(list: impl Iterator<Item = u32>, total: Option<u32>, summary: bool) -> Value {
    let (mut episodes, mut playables) = (Vec::new(), serde_json::Map::new());
    for i in list {
        episodes.push(json!({"id": ep_id(i), "type": "Episode", "title": format!("Name {i}"), "seasonNumber": i / 10 + 1, "episodeNumber": i % 10 + 1}));
        playables.insert(format!("tvs.sbd.4000:E:{i}"), entry_of("http://127.0.0.1:1", &format!("e{i}.m3u8"), &ep_id(i)));
    }
    let mut data = json!({"episodes": episodes, "playables": playables});
    if let Some(n) = total {
        data["totalEpisodeCount"] = json!(n);
    }
    if summary {
        let n = total.unwrap_or(10).div_ceil(10);
        data["seasonSummaries"] = (1..=n).map(|s| json!({"seasonNumber": s, "title": format!("Part {s}"), "episodeCount": 10})).collect();
    }
    json!({ "data": data })
}

/// What a show of `total` episodes gave.
struct Paged {
    episodes: Vec<Episode>,
    seasons: Vec<Season>,
    log: String,
    /// The query of each `episodes` request.
    queries: Vec<Vec<(String, String)>>,
    /// The `playables` entries that were kept.
    kept: HashMap<String, Value>,
}

impl Paged {
    fn tokens(&self) -> Vec<&str> {
        self.queries.iter().filter_map(|q| q.iter().find(|(n, _)| n == "nextToken")).map(|(_, v)| v.as_str()).collect()
    }

    /// The episodes are those of `want`, in this order, and each has its own entry.
    fn has(&self, want: impl Iterator<Item = u32>) {
        let want: Vec<u32> = want.collect();
        assert_eq!(self.episodes.iter().map(|e| e.id.clone()).collect::<Vec<_>>(), want.iter().map(|i| ep_id(*i)).collect::<Vec<_>>());
        assert_eq!(self.kept.len(), want.len());
        for i in want {
            let url = self.kept[&ep_id(i)].pointer("/assets/hlsUrl").unwrap().as_str().unwrap();
            assert!(url.contains(&format!("/e{i}.m3u8")), "{url}");
        }
    }
}

/// Reads a show: `first` is the first answer, `page(start)` the answer of `nextToken=<start>:10`.
fn paged(tag: &str, first: Value, page_of: impl Fn(u32) -> (u16, Value) + Send + Sync + 'static) -> Paged {
    let query = |path: &str| -> Vec<(String, String)> { Url::parse("http://127.0.0.1").unwrap().join(path).unwrap().query_pairs().into_owned().collect() };
    let s = Server::new(move |path, _| match path.split('?').next().unwrap() {
        "/" => (200, format!("{PAGE}{}", page("143441"))),
        "/api/uts/v3/shows/umc.cmc.1/episodes" => match query(path).iter().find(|(n, _)| n == "nextToken") {
            None => (200, first.to_string()),
            Some((_, t)) => {
                let (status, v) = page_of(t.strip_suffix(":10").unwrap().parse().unwrap());
                (status, v.to_string())
            }
        },
        _ => (404, String::new()),
    });
    let d = dir(tag);
    let c = catalog(&s, &d.0, no_refresh());
    let seasons = c.seasons("umc.cmc.1").unwrap();
    let queries: Vec<_> = s.requests("/episodes?").iter().map(|q| query(q.split(' ').nth(1).unwrap())).collect();
    // The page shows what was read, without a new request.
    let show = {
        let st = c.lock();
        st.shows.get("umc.cmc.1").or(st.partial.get("umc.cmc.1")).unwrap().clone()
    };
    for n in show.episodes.iter().map(|e| e.season).collect::<HashSet<_>>() {
        assert_eq!(c.episodes(&format!("umc.cmc.1/{n}"), 0).unwrap().items.len(), show.episodes.iter().filter(|e| e.season == n).count());
    }
    assert_eq!(s.requests("/episodes?").len(), queries.len());
    // The log line of the same answers.
    let session = c.session().unwrap().1;
    let pages = c.episode_pages(&session, "umc.cmc.1").unwrap();
    let kept = c.lock().playables.clone();
    let log = show_log(&show, kept.len(), &pages);
    Paged { episodes: show.episodes.clone(), seasons, log, queries, kept }
}

/// The page from `start` of a show of `total` episodes.
fn ten(start: u32, total: u32) -> (u16, Value) {
    (200, ep_answer(start..(start + 10).min(total), Some(total), false))
}

/// 50 episodes, 6 of them in the first answer: all are read, with the requests of the web client.
#[test]
fn episode_pages_read_all() {
    let p = paged("pages50", ep_answer(0..6, Some(50), true), |s| ten(s, 50));
    p.has(0..50);
    assert_eq!(p.log, "[appletv] show seasons=5 episodes=50/50 playable=50 pages=6 stopped=end");
    assert_eq!(p.seasons.iter().map(|s| (s.number, s.short_name.as_str(), s.episode_count)).collect::<Vec<_>>(), [(1, "Part 1", 10), (2, "Part 2", 10), (3, "Part 3", 10), (4, "Part 4", 10), (5, "Part 5", 10)]);
    assert_eq!(p.tokens(), ["0:10", "10:10", "20:10", "30:10", "40:10"]);
    let names = |q: &[(String, String)]| q.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>();
    assert_eq!(names(&p.queries[0]), [&PARAMS[..], &["includeSeasonSummary"]].concat());
    assert_eq!(p.queries[0].last().unwrap().1, "true");
    for q in &p.queries[1..] {
        // So no `ctx_agid` and no `ctx_brand`.
        assert_eq!(names(q), [&PARAMS[..], &["nextToken", "selectedSeasonEpisodesOnly", "includeSeasonSummary"]].concat());
        assert!(q[PARAMS.len() + 1..].iter().all(|(_, v)| v == "false"));
        assert_eq!(q[..PARAMS.len()], p.queries[0][..PARAMS.len()]);
    }
}

#[test]
fn episode_pages_not_needed() {
    let p = paged("pages4", ep_answer(0..4, Some(4), true), |s| ten(s, 4));
    p.has(0..4);
    assert_eq!((p.queries.len(), p.log.as_str()), (1, "[appletv] show seasons=1 episodes=4/4 playable=4 pages=1 stopped=none"));
    let p = paged("pagesnototal", ep_answer(0..6, None, true), |s| ten(s, 50));
    p.has(0..6);
    assert_eq!((p.queries.len(), p.log.as_str()), (1, "[appletv] show seasons=1 episodes=6/- playable=6 pages=1 stopped=no_total"));
}

/// An empty page and a failed one stop the reading; what was read shows.
#[test]
fn episode_pages_stop_early() {
    let p = paged("pagesempty", ep_answer(0..6, Some(50), true), |s| if s == 20 { (200, ep_answer(0..0, Some(50), false)) } else { ten(s, 50) });
    p.has(0..20);
    assert_eq!((p.queries.len(), p.log.as_str()), (4, "[appletv] show seasons=5 episodes=20/50 playable=20 pages=4 stopped=empty"));
    let error = "[appletv] show seasons=5 episodes=20/50 playable=20 pages=4 stopped=error nextToken=20:10";
    for (tag, bad) in [("pages500", (500, json!({}))), ("pagesparse", (200, json!({"data": {}})))] {
        let p = paged(tag, ep_answer(0..6, Some(50), true), move |s| if s == 20 { bad.clone() } else { ten(s, 50) });
        p.has(0..20);
        assert_eq!((p.queries.len(), p.log.as_str()), (4, error));
    }
}

#[test]
fn episode_pages_limit() {
    let p = paged("pages400", ep_answer(0..6, Some(400), true), |s| ten(s, 400));
    p.has(0..300);
    assert_eq!((p.queries.len(), p.tokens().last().copied()), (31, Some("290:10")));
    assert!(p.log.ends_with(" episodes=300/400 playable=300 pages=31 stopped=limit"), "{}", p.log);
}

/// The first answer is from the middle: a page with only known episodes does not end the reading,
/// no episode is there twice, and the order is that of the numbers.
#[test]
fn episode_pages_from_the_middle() {
    let p = paged("pagesmiddle", ep_answer(10..21, Some(30), true), |s| ten(s, 30));
    p.has(0..30);
    assert!(p.log.ends_with(" episodes=30/30 playable=30 pages=4 stopped=end"), "{}", p.log);
    let p = paged("pagestwoseasons", ep_answer(7..13, Some(20), true), |s| ten(s, 20));
    p.has(0..20);
    assert_eq!(p.episodes.iter().map(|e| (e.season, e.number)).collect::<Vec<_>>(), (0..20).map(|i| (i / 10 + 1, i % 10 + 1)).collect::<Vec<_>>());
}

/// An entry that only a later page has is kept, also for an episode of the first answer.
#[test]
fn episode_pages_playables() {
    let mut first = ep_answer(0..6, Some(20), true);
    first["data"]["playables"] = json!({});
    paged("pagesplay", first, |s| ten(s, 20)).has(0..20);
}

/// A season that the summary does not have is there too: its episodes could not be opened.
#[test]
fn episode_pages_season_without_a_summary() {
    let mut first = ep_answer(0..6, Some(51), true);
    first["data"]["seasonSummaries"].as_array_mut().unwrap().truncate(5);
    // `paged` opens each season.
    let p = paged("pagesnosummary", first, |s| ten(s, 51));
    p.has(0..51);
    assert_eq!(p.seasons.len(), 6);
    assert_eq!((p.seasons[5].number, p.seasons[5].short_name.as_str(), p.seasons[5].episode_count), (6, "", 1));
}

/// Season 0 (the specials) is a season of its own, with or without a summary: season 1 does not
/// count its episodes and comes before it. An episode without a `seasonNumber` is of season 1.
#[test]
fn specials_are_not_season_1() {
    for (tag, summary) in [("specials", json!(null)), ("specialssum", json!([{"seasonNumber": 1, "title": "Part 1", "episodeCount": 3}]))] {
        let mut first = ep_answer(0..5, Some(5), false);
        first["data"]["seasonSummaries"] = summary;
        let eps = first["data"]["episodes"].as_array_mut().unwrap();
        // Episodes 3 and 4 are the specials, episode 2 has no season.
        for (i, n) in [(3, 1), (4, 2)] {
            eps[i]["seasonNumber"] = json!(0);
            eps[i]["episodeNumber"] = json!(n);
        }
        eps[2].as_object_mut().unwrap().remove("seasonNumber");
        let p = paged(tag, first, |_| (404, Value::Null));
        assert_eq!(p.seasons.iter().map(|s| (s.number, s.episode_count)).collect::<Vec<_>>(), [(1, 3), (0, 2)], "{tag}");
        let of = |n: u32| p.episodes.iter().filter(|e| e.season == n).map(|e| e.id.clone()).collect::<Vec<_>>();
        assert_eq!((of(0), of(1)), (vec![ep_id(3), ep_id(4)], vec![ep_id(0), ep_id(1), ep_id(2)]), "{tag}");
    }
}

/// After a failed page the next details page reads the show again; a show read to its end is not
/// asked for again.
#[test]
fn episode_pages_read_again_after_a_failure() {
    let d = dir("pagesagain");
    let ok = Arc::new(AtomicBool::new(false));
    let good = ok.clone();
    let s = Server::new(move |path, _| match path.split('?').next().unwrap() {
        "/" => (200, format!("{PAGE}{}", page("143441"))),
        "/api/uts/v3/shows/umc.cmc.1/episodes" => match path.split_once("nextToken=").map(|(_, t)| t.split_once("%3A").unwrap().0.parse().unwrap()) {
            None => (200, ep_answer(0..6, Some(30), true).to_string()),
            Some(20) if !good.load(Ordering::SeqCst) => (500, String::new()),
            Some(start) => (200, ten(start, 30).1.to_string()),
        },
        _ => (404, String::new()),
    });
    let c = catalog(&s, &d.0, no_refresh());
    let requests = || s.requests("/episodes?").len();
    let season = |n: u32| c.episodes(&format!("umc.cmc.1/{n}"), 0).map(|p| p.items.len());
    c.seasons("umc.cmc.1").unwrap();
    // The page that is open shows what was read, without a new request.
    assert_eq!((season(1), season(2), season(3).is_err()), (Ok(10), Ok(10), true));
    assert!(c.lock().shows.is_empty());
    assert_eq!((requests(), c.lock().playables.len()), (4, 20));
    ok.store(true, Ordering::SeqCst);
    c.seasons("umc.cmc.1").unwrap();
    assert_eq!((requests(), season(3)), (8, Ok(10)));
    assert!(c.lock().partial.is_empty());
    c.seasons("umc.cmc.1").unwrap();
    assert_eq!((requests(), season(1)), (8, Ok(10)));
}

/// The login expires between 2 pages: the expired login, not a part of the episodes.
#[test]
fn episode_pages_expired_login() {
    let d = dir("pages401");
    login(&d.0, USER);
    let expired = AtomicBool::new(false);
    let s = Server::new(move |path, _| match path.split('?').next().unwrap() {
        "/" => (200, PAGE.into()),
        "/assets/b.js" => (200, format!("t=\"{}\"", jwt(NOW + 100))),
        "/v1/me/account" if !expired.load(Ordering::SeqCst) => account_tw(),
        "/tw" => (200, page("143470")),
        "/api/uts/v3/shows/umc.cmc.1/episodes" if !path.contains("nextToken=") => (200, ep_answer(0..6, Some(50), true).to_string()),
        "/api/uts/v3/shows/umc.cmc.1/episodes" if path.contains("nextToken=0%3A10") => (200, ten(0, 50).1.to_string()),
        "/api/uts/v3/shows/umc.cmc.1/episodes" => {
            expired.store(true, Ordering::SeqCst);
            (401, String::new())
        }
        _ => (401, String::new()),
    });
    let c = catalog(&s, &d.0, Box::new(|| anyhow::bail!("no update")));
    assert_eq!(c.seasons("umc.cmc.1"), Err(CatalogError::NotLoggedIn("appletv")));
    assert_eq!(s.requests("nextToken=").len(), 2);
    assert!(c.lock().shows.is_empty() && c.lock().partial.is_empty());
}

/// The names of the fields, no values.
#[test]
fn episode_keys_log() {
    let line = keys_log(&ep_answer(0..2, Some(4), true));
    let (head, keys) = line.split_once('=').unwrap();
    assert_eq!(head, "[appletv] episodes data keys");
    assert_eq!(keys.split(',').collect::<HashSet<_>>(), HashSet::from(["episodes", "playables", "seasonSummaries", "totalEpisodeCount"]));
}

/// REQ-ATV-041 (2), (3): the details of a movie; its playback asks for the `hlsUrl` of the answer.
#[test]
fn movie_details_and_play() {
    let hls = Server::new(|_, _| (404, String::new()));
    let (s, d) = (serve_with(hls.base.clone(), |_| account_tw()), dir("movie"));
    login(&d.0, USER);
    let mut c = catalog(&s, &d.0, no_refresh());
    c.allowed = |u| u.host_str() == Some("127.0.0.1");
    c.home(20, 20).unwrap();
    let x = c.details("umc.cmc.3").unwrap();
    assert_eq!((x.kind, x.title.as_str(), x.synopsis.as_str()), (Kind::Movie, "account three", "About three"));
    assert_eq!((x.year, x.runtime_s, x.maturity.as_deref(), &x.extra.genres[..]), (Some(2020), Some(5400), Some("12+"), &["Drama".to_string()][..]));
    let q = s.requests("/movies/umc.cmc.3");
    assert!(q[0].lines().next().unwrap().contains("&ctx_agid=123456a7"));
    assert!(c.open_title("umc.cmc.3").is_err(), "the playlist is HTTP 404");
    assert_eq!(hls.requests("GET").len(), 1);
    assert_eq!(hls.requests("/movie.m3u8?id=SECRETQUERY&cc=TW").len(), 1);
    // Play used what the details page has.
    assert_eq!(s.requests("/movies/umc.cmc.3").len(), 1);
}

/// REQ-ATV-041 (4): an episode plays the `hlsUrl` of its own entry, never that of another one.
#[test]
fn episode_play() {
    let hls = Server::new(|_, _| (404, String::new()));
    let (s, d) = (serve_with(hls.base.clone(), |_| account_tw()), dir("episode"));
    login(&d.0, USER);
    let mut c = catalog(&s, &d.0, no_refresh());
    c.allowed = |u| u.host_str() == Some("127.0.0.1");
    c.home(20, 20).unwrap();
    c.seasons("umc.cmc.1").unwrap();
    for (id, file) in [("umc.cmc.11", "/e11.m3u8?"), ("umc.cmc.12", "/e12.m3u8?")] {
        assert!(c.open_title(id).is_err());
        let last = hls.seen.lock().unwrap().last().unwrap().clone();
        assert!(last.contains(file), "{id}");
    }
    assert_eq!(s.requests("/episodes").len(), 1);
    assert_eq!(c.open_title("umc.cmc.21").err().unwrap().to_string(), "這部影片沒有可以播放的內容");
    assert_eq!(hls.requests("GET").len(), 2);
    // The answers were dropped while the page was open: read again.
    c.reload();
    assert!(c.open_title("umc.cmc.12").is_err());
    assert_eq!(hls.requests("/e12.m3u8").len(), 2);
}

/// Without a login, or with an expired one, a play says so (the re-login screen), before any
/// playlist request.
#[test]
fn play_needs_a_login() {
    let hls = Server::new(|_, _| (404, String::new()));
    let ok = Arc::new(AtomicBool::new(true));
    let good = ok.clone();
    let (s, d) = (serve_with(hls.base.clone(), move |_| if good.load(Ordering::SeqCst) { account_tw() } else { (401, String::new()) }), dir("playlogin"));
    let mut c = catalog(&s, &d.0, Box::new(|| anyhow::bail!("no update")));
    c.allowed = |u| u.host_str() == Some("127.0.0.1");
    let expired = |c: &AppleCatalog| assert_eq!(c.open_title("umc.cmc.3").err().unwrap().downcast_ref(), Some(&CatalogError::NotLoggedIn("appletv")));
    set_region(&d.0, "tw");
    c.home(20, 20).unwrap();
    expired(&c);
    login(&d.0, USER);
    c.home(20, 20).unwrap();
    c.details("umc.cmc.3").unwrap();
    ok.store(false, Ordering::SeqCst);
    expired(&c);
    assert!(hls.seen.lock().unwrap().is_empty());
}

/// HTTP 401 of a title request: `me/account` says whether the login expired.
#[test]
fn title_request_401() {
    let d = dir("title401");
    login(&d.0, USER);
    let s = Server::new(|path, head| match path.split('?').next().unwrap() {
        "/" => (200, PAGE.into()),
        "/assets/b.js" => (200, format!("t=\"{}\"", jwt(NOW + 100))),
        "/v1/me/account" if header(head, "media-user-token") == Some(FRESH) => account_tw(),
        "/v1/me/account" => (401, String::new()),
        "/api/uts/v3/movies/umc.cmc.3" if header(head, "media-user-token") == Some(FRESH) => (200, movie_answer("http://127.0.0.1:1", "fresh")),
        _ => (401, String::new()),
    });
    let ready = |refresh: Refresh| {
        let c = catalog(&s, &d.0, refresh);
        let mut st = c.current();
        st.session = Some(Arc::new(Session { params: Vec::new(), ctx_agid: HashMap::new(), set_cookie: Vec::new() }));
        st.kinds.insert("umc.cmc.3".into(), Kind::Movie);
        drop(st);
        c
    };
    assert_eq!(ready(Box::new(|| anyhow::bail!("no update"))).details("umc.cmc.3"), Err(CatalogError::NotLoggedIn("appletv")));
    let at = d.0.clone();
    let c = ready(Box::new(move || {
        login(&at, FRESH);
        Ok(Secret::new(FRESH))
    }));
    assert_eq!(c.details("umc.cmc.3").unwrap().title, "fresh three");
}

#[test]
fn dates_and_links() {
    assert_eq!((year(&json!(0)), year(&json!("2024-05-01")), year(&json!("x")), year(&json!(null))), (Some(1970), Some(2024), None, None));
    let m = ctx_agids(r#""/a/umc.cmc.1a?ctx_agid=11" /b/umc.cmc.2b" x?ctx_agid=22 umc.cmc.3c?ctx_agid=&y=1"#);
    assert_eq!(m, HashMap::from([("umc.cmc.1a".to_string(), "11".to_string())]));
}

// ---------------------------------------------------------------- search

/// REQ-ATV-042 (1), (2): 1 request with the parameters of the home page, `searchTerm` and
/// `topResultsOnly`, no others; the results are those of the answer.
#[test]
fn search_request_and_results() {
    let (s, d) = (serve(|_| account_tw()), dir("search"));
    login(&d.0, USER);
    let c = catalog(&s, &d.0, no_refresh());
    // No home before it.
    let p = c.search(" a&b 片 ", 0).unwrap();
    let got: Vec<_> = p.items.iter().map(|t| (t.id.as_str(), t.title.as_str(), t.kind)).collect();
    assert_eq!(got, [("umc.cmc.1", "Found show", Kind::Show), ("umc.cmc.3", "Found movie", Kind::Movie), ("umc.cmc.55", "Found episode", Kind::Episode)]);
    assert_eq!(p.next, None);
    assert!(p.items[0].poster.is_some());
    let q = s.requests("/uts/v3/search");
    assert_eq!(q.len(), 1, "and no `search/hints`");
    let path = q[0].split(' ').nth(1).unwrap();
    let query: Vec<(String, String)> = Url::parse(&s.base).unwrap().join(path).unwrap().query_pairs().into_owned().collect();
    let names: Vec<&str> = query.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, [&PARAMS[..], &["searchTerm", "topResultsOnly"]].concat());
    let value = |n: &str| query.iter().find(|(k, _)| k == n).unwrap().1.as_str();
    assert_eq!((value("searchTerm"), value("topResultsOnly"), value("sf")), ("a&b 片", "true", "143470"));
    assert_eq!(header(&q[0], "media-user-token"), Some(USER));
    // No term, or a next page: no request.
    assert!(c.search("  ", 0).unwrap().items.is_empty() && c.search("a", 1).unwrap().items.is_empty());
    assert_eq!(s.requests("/uts/v3/search").len(), 1);
}

/// Only the results of the last term are kept. The cards of the home and the open titles stay.
#[test]
fn new_search_drops_the_old_results() {
    let d = dir("searchnew");
    login(&d.0, USER);
    let s = Server::new(|path, _| match path.split('?').next().unwrap() {
        "/" => (200, PAGE.into()),
        "/assets/b.js" => (200, format!("t=\"{}\"", jwt(NOW + 100))),
        "/v1/me/account" => account_tw(),
        "/tw" => (200, page("143470")),
        HOME => (200, home("account")),
        SEARCH => {
            let id = if path.contains("searchTerm=one") { "umc.cmc.51" } else { "umc.cmc.52" };
            (200, json!({"data": {"canvas": {"shelves": [{"items": [item(id, "Episode", id)]}]}}}).to_string())
        }
        _ => (404, String::new()),
    });
    let c = catalog(&s, &d.0, no_refresh());
    c.home(20, 20).unwrap();
    let found = || c.lock().found.keys().cloned().collect::<Vec<_>>();
    c.search("one", 0).unwrap();
    assert_eq!(found(), ["umc.cmc.51"]);
    c.search("two", 0).unwrap();
    assert_eq!(found(), ["umc.cmc.52"]);
    assert_eq!(c.details("umc.cmc.52").unwrap().title, "umc.cmc.52");
    assert_eq!(c.title("umc.cmc.1").unwrap().title, "account one");
    assert!(c.lock().kinds.contains_key("umc.cmc.51"));
}

/// A server before `s` that answers each connection in its own thread. A request with `slow` in it
/// says so on the first channel and waits for the second one.
fn delayed(s: &Server, slow: &'static str) -> (String, std::sync::mpsc::Receiver<()>, std::sync::mpsc::Sender<()>) {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpListener, TcpStream};
    let (arrived, wait) = std::sync::mpsc::channel();
    let (go, held) = std::sync::mpsc::channel::<()>();
    let held = Arc::new(Mutex::new(held));
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let to = s.base.trim_start_matches("http://").to_string();
    std::thread::spawn(move || {
        for from in l.incoming() {
            let (mut from, to, arrived, held) = (from.unwrap(), to.clone(), arrived.clone(), held.clone());
            std::thread::spawn(move || {
                let mut head = String::new();
                let mut r = BufReader::new(from.try_clone().unwrap());
                while r.read_line(&mut head).is_ok_and(|n| n > 2) {}
                if head.contains(slow) {
                    arrived.send(()).unwrap();
                    let _ = held.lock().unwrap().recv_timeout(Duration::from_secs(20));
                }
                let mut service = TcpStream::connect(to).unwrap();
                service.write_all(head.as_bytes()).unwrap();
                let mut answer = Vec::new();
                service.read_to_end(&mut answer).unwrap();
                let _ = from.write_all(&answer);
            });
        }
    });
    (base, wait, go)
}

/// The answer of the older term comes after that of the newer one: the newer results stay.
#[test]
fn late_search_keeps_the_new_results() {
    let d = dir("searchlate");
    let s = Server::new(|path, _| match path.split('?').next().unwrap() {
        "/" => (200, format!("{PAGE}{}", page("143441"))),
        SEARCH => {
            let id = if path.contains("searchTerm=one") { "umc.cmc.51" } else { "umc.cmc.52" };
            (200, json!({"data": {"canvas": {"shelves": [{"items": [item(id, "Episode", id)]}]}}}).to_string())
        }
        _ => (404, String::new()),
    });
    let (base, arrived, go) = delayed(&s, "searchTerm=one");
    let c = AppleCatalog::new(Url::parse(&base).unwrap(), Client::for_test(&base, now), d.0.clone(), d.0.join("services.json"), no_refresh());
    std::thread::scope(|t| {
        let old = t.spawn(|| c.search("one", 0).unwrap());
        arrived.recv_timeout(Duration::from_secs(20)).unwrap();
        c.search("two", 0).unwrap();
        go.send(()).unwrap();
        assert_eq!(old.join().unwrap().items[0].id, "umc.cmc.51");
    });
    assert_eq!(c.lock().found.keys().collect::<Vec<_>>(), ["umc.cmc.52"]);
    assert_eq!(c.details("umc.cmc.52").unwrap().title, "umc.cmc.52");
}

/// The login changes before the answer comes: the new state gets nothing of the old login, also when
/// the same term was asked for again.
#[test]
fn search_during_a_login_change_is_not_kept() {
    for again in [false, true] {
        let d = dir(if again { "searchepoch2" } else { "searchepoch1" });
        let s = Server::new(|path, _| match path.split('?').next().unwrap() {
            "/" => (200, format!("{PAGE}{}", page("143441"))),
            SEARCH => (200, search_answer()),
            _ => (404, String::new()),
        });
        let (c, arrived, go) = delayed_catalog(&s, &d.0, "searchTerm=one");
        std::thread::scope(|t| {
            let old = t.spawn(|| c.search("one", 0).unwrap());
            arrived.recv_timeout(Duration::from_secs(20)).unwrap();
            assert_eq!(c.lock().term, "one");
            c.reload();
            assert_eq!(c.lock().term, "");
            if again {
                // As a search of the new login that has no answer yet.
                c.lock().term = "one".into();
            }
            go.send(()).unwrap();
            assert!(!old.join().unwrap().items.is_empty());
        });
        assert!(c.lock().found.is_empty() && c.lock().session.is_none());
        assert!(c.title("umc.cmc.55").is_none());
        assert!(c.details("umc.cmc.55").is_err());
    }
}

/// A catalog of which the requests with `slow` wait.
fn delayed_catalog(s: &Server, d: &Path, slow: &'static str) -> (AppleCatalog, std::sync::mpsc::Receiver<()>, std::sync::mpsc::Sender<()>) {
    let (base, arrived, go) = delayed(s, slow);
    let c = AppleCatalog::new(Url::parse(&base).unwrap(), Client::for_test(&base, now), d.to_path_buf(), d.join("services.json"), no_refresh());
    (c, arrived, go)
}

/// A home of the same login and region comes during a search: the results are kept, and so is what
/// was read before. Only the rows are new.
#[test]
fn home_of_the_same_login_keeps_the_search() {
    let (s, d) = (serve(|_| account_tw()), dir("searchhome"));
    login(&d.0, USER);
    let (c, arrived, go) = delayed_catalog(&s, &d.0, "searchTerm=one");
    let old = c.home(20, 20).unwrap();
    assert!(c.lock().account);
    c.seasons("umc.cmc.1").unwrap();
    let epoch = c.lock().epoch;
    std::thread::scope(|t| {
        let search = t.spawn(|| c.search("one", 0).unwrap());
        arrived.recv_timeout(Duration::from_secs(20)).unwrap();
        let new = c.home(20, 20).unwrap();
        assert!(new.generation > old.generation);
        go.send(()).unwrap();
        search.join().unwrap();
    });
    assert_eq!(c.details("umc.cmc.55").unwrap().title, "Found episode");
    assert_eq!(c.row_op(&old.rows[0], 0, 20, 20), Err(CatalogError::StaleRow));
    let kept = |c: &AppleCatalog| {
        let st = c.lock();
        (st.epoch, st.found.len(), st.shows.len(), st.playables.contains_key("umc.cmc.11"))
    };
    assert_eq!(kept(&c), (epoch, 3, 1, true));
    // The search was done before the home.
    c.home(20, 20).unwrap();
    assert_eq!(kept(&c), (epoch, 3, 1, true));
    assert_eq!(c.details("umc.cmc.55").unwrap().title, "Found episode");
}

/// Without a login the region of `services.json` counts: another one drops everything.
#[test]
fn home_of_another_region_drops_the_answers() {
    let (s, d) = (serve(|_| account_tw()), dir("regionchange"));
    set_region(&d.0, "jp");
    let c = catalog(&s, &d.0, no_refresh());
    c.home(20, 20).unwrap();
    c.search("one", 0).unwrap();
    c.seasons("umc.cmc.1").unwrap();
    let epoch = c.lock().epoch;
    assert!(!c.lock().found.is_empty() && !c.lock().shows.is_empty());
    set_region(&d.0, "tw");
    c.home(20, 20).unwrap();
    let st = c.lock();
    assert_eq!(st.epoch, epoch + 1);
    assert!(st.found.is_empty() && st.term.is_empty() && st.shows.is_empty() && st.playables.is_empty());
}

/// The login changes while a home loads, and the new login has a session by then: that home is not
/// one of the same login.
#[test]
fn home_from_before_a_login_change_drops_the_answers() {
    let (s, d) = (serve(|_| account_tw()), dir("homeepoch"));
    let (c, arrived, go) = delayed_catalog(&s, &d.0, HOME);
    std::thread::scope(|t| {
        let home = t.spawn(|| c.home(20, 20).unwrap());
        arrived.recv_timeout(Duration::from_secs(20)).unwrap();
        c.reload();
        c.search("one", 0).unwrap();
        let epoch = c.lock().epoch;
        go.send(()).unwrap();
        home.join().unwrap();
        assert_eq!(c.lock().epoch, epoch + 1);
    });
    assert!(c.lock().found.is_empty());
}

/// The login changes during the home and again during its retry, and nothing reads the state after
/// that: the results of the login in between are not kept.
#[test]
fn second_login_change_during_the_home_drops_the_search() {
    let (s, d) = (serve(|_| account_tw()), dir("hometwice"));
    let (c, arrived, go) = delayed_catalog(&s, &d.0, HOME);
    let wait = || arrived.recv_timeout(Duration::from_secs(20)).unwrap();
    std::thread::scope(|t| {
        let home = t.spawn(|| c.home(20, 20).unwrap());
        wait();
        login(&d.0, USER);
        go.send(()).unwrap();
        // The retry, with the login. A search gives the state a session of the same region.
        wait();
        c.search("one", 0).unwrap();
        assert!(c.lock().account && !c.lock().found.is_empty());
        std::fs::remove_file(c.login_file()).unwrap();
        go.send(()).unwrap();
        home.join().unwrap();
    });
    let st = c.lock();
    assert!(st.found.is_empty() && st.term.is_empty());
}

#[test]
fn search_answers_and_errors() {
    assert_eq!(results(&json!({"data": {"canvas": {"shelves": []}}})), Ok(Vec::new()));
    assert!(matches!(results(&json!({"data": {}})), Err(CatalogError::Parse(_))));
    // HTTP 401 and `me/account` says expired: the expired login, not a failed search.
    let d = dir("search401");
    login(&d.0, USER);
    let ok = Arc::new(AtomicBool::new(true));
    let good = ok.clone();
    let s = Server::new(move |path, _| match path.split('?').next().unwrap() {
        "/" => (200, PAGE.into()),
        "/assets/b.js" => (200, format!("t=\"{}\"", jwt(NOW + 100))),
        "/v1/me/account" if good.load(Ordering::SeqCst) => account_tw(),
        "/tw" => (200, page("143470")),
        HOME => (200, home("account")),
        SEARCH if good.load(Ordering::SeqCst) => (500, String::new()),
        _ => (401, String::new()),
    });
    let c = catalog(&s, &d.0, Box::new(|| anyhow::bail!("no update")));
    c.home(20, 20).unwrap();
    assert_eq!(c.search("secret term", 0), Err(CatalogError::Api("search: HTTP 500".into())));
    ok.store(false, Ordering::SeqCst);
    assert_eq!(c.search("a", 0), Err(CatalogError::NotLoggedIn("appletv")));
}

/// REQ-ATV-042 (3): a result opens the details of its kind.
#[test]
fn search_result_opens_the_details() {
    let (s, d) = (serve(|_| account_tw()), dir("searchopen"));
    login(&d.0, USER);
    let c: Arc<dyn Source> = Arc::new(catalog(&s, &d.0, no_refresh()));
    let mut l = Loader::new(Sources::from([(ATV, c.clone())]), Arc::new(|| {}));
    let mut m = Model::new(&[ATV], Instant::now());
    settle(&mut m, &mut l);
    m.open_search(Instant::now());
    m.search_edit("a".into(), Instant::now() - Duration::from_secs(5));
    m.tick(Instant::now());
    settle(&mut m, &mut l);
    // The results show, no failed group.
    assert!(m.search.shown().iter().all(|g| g.load == crate::browse::Load::Ready));
    let (service, show) = m.search.result((0, 0)).unwrap();
    assert_eq!((service, show.title.as_str(), show.kind), (ATV, "Found show", Kind::Show));
    m.open_details(service, show, Instant::now());
    settle(&mut m, &mut l);
    assert_eq!(s.requests("/uts/v3/shows/umc.cmc.1?").len(), 1);
    assert_eq!(s.requests("/uts/v3/shows/umc.cmc.1/episodes?").len(), 1);
    assert_eq!(m.details.as_ref().unwrap().data.as_ref().unwrap().title, "account one");
    // A movie: with the `ctx_agid` of its link in the search answer.
    assert_eq!(c.details("umc.cmc.3").unwrap().kind, Kind::Movie);
    assert!(s.requests("/movies/umc.cmc.3")[0].lines().next().unwrap().contains("&ctx_agid=77b"));
    // A kind without a request of its own: what the search gave.
    assert_eq!(c.details("umc.cmc.55").unwrap().title, "Found episode");
}

// ---------------------------------------------------------------- continue watching

/// An item of the "continue watching" shelf at `at` of `length` seconds; it plays `<hls>/<id>`.
/// An episode names its show, as in the real answer.
fn up_next_item(hls: &str, id: &str, kind: &str, at: u32, length: u32, done: bool) -> Value {
    let mut v = item(id, kind, id);
    if kind == "Episode" {
        v["showId"] = json!("umc.cmc.1");
    }
    v["playable"] = entry(hls, id);
    v["playable"]["playEvent"] = json!({"contentPlayCursorInSeconds": at, "contentMediaLengthInSeconds": length, "isDone": done});
    v
}

/// A service whose home has the "continue watching" shelf in second place, with an old item.
/// `up_next`: the answer of the shelf request.
fn up_next_service(hls: String, up_next: impl Fn() -> (u16, String) + Send + Sync + 'static) -> Server {
    up_next_service_with(hls, "ctx_brand=b1&ctx_cvs=c1&ctx_shelf=s1&other=x", account_tw, up_next)
}

/// `up_next_service` with the `query` of the shelf's address and the `me/account` answer.
fn up_next_service_with(hls: String, query: &'static str, account: impl Fn() -> (u16, String) + Send + Sync + 'static, up_next: impl Fn() -> (u16, String) + Send + Sync + 'static) -> Server {
    Server::new(move |path, _| match path.split('?').next().unwrap() {
        "/" => (200, format!("{PAGE}{}", page("143441"))),
        "/assets/b.js" => (200, format!("t=\"{}\"", jwt(NOW + 100))),
        "/v1/me/account" => account(),
        "/tw" => (200, page("143470")),
        HOME => (200, json!({"data": {"canvas": {"shelves": [
            {"id": "s.a", "header": {"title": "Alpha"}, "items": [item("umc.cmc.3", "Movie", "three")]},
            {"id": "s.up", "header": {"title": "Up"}, "displayType": UP_NEXT_TYPE, "url": format!("https://tv.example/tw/shelf/a?{query}"),
                "items": [up_next_item(&hls, "umc.cmc.3", "Movie", 1, 5400, false)]},
        ]}}}).to_string()),
        UP_NEXT => up_next(),
        "/api/uts/v3/movies/umc.cmc.3" => (200, movie_answer(&hls, "account")),
        _ => (404, String::new()),
    })
}

/// The answer of the shelf request. As the real one (`docs/qa/DEF-MP4-MULTI-TRACK.md` section 5),
/// it has no `displayType`: only the shelf in the home answer has it.
fn shelf_answer(items: Value) -> (u16, String) {
    (200, json!({"data": {"shelf": {"id": "s.up", "items": items}}}).to_string())
}

/// REQ-ATV-043 (4): the form of the real answer, 3 episodes with their show. All 3 are cards.
#[test]
fn continue_watching_episodes() {
    let s = up_next_service("http://127.0.0.1:1".into(), || {
        let i = |id: &str, at: u32, length: u32| up_next_item("http://127.0.0.1:1", id, "Episode", at, length, false);
        shelf_answer(json!([i("umc.cmc.e1", 600, 2400), i("umc.cmc.e2", 326, 3171), i("umc.cmc.e3", 0, 3504)]))
    });
    let d = dir("upnexteps");
    login(&d.0, USER);
    let c = Arc::new(catalog(&s, &d.0, no_refresh()));
    let mut l = Loader::new(Sources::from([(ATV, c as Arc<dyn Source>)]), Arc::new(|| {}));
    let mut m = Model::new(&[ATV], Instant::now());
    settle(&mut m, &mut l);
    let row = m.home.rows[1].row.clone();
    assert_eq!((row.name.as_str(), row.context.as_str()), ("Up", CONTINUE));
    assert_eq!(row.items.iter().map(|t| (t.id.as_str(), t.kind)).collect::<Vec<_>>(), ["umc.cmc.e1", "umc.cmc.e2", "umc.cmc.e3"].map(|id| (id, Kind::Episode)));
    let bars: Vec<Option<f32>> = row.items.iter().map(|t| m.card_progress(ATV, t, true, false).0.map(|p| p.0)).collect();
    assert_eq!(bars, [Some(0.25), Some(326.0 / 3171.0), None]);
}

/// REQ-ATV-043 (1)..(3), through the browse window: the bar of each card, and where the play
/// button of its page starts.
#[test]
fn continue_watching_bars_and_starts() {
    let hls = Server::new(|_, _| (404, String::new()));
    let at = hls.base.clone();
    let s = up_next_service(hls.base.clone(), move || {
        let i = |id: &str, kind: &str, pos: u32, done: bool| up_next_item(&at, id, kind, pos, 2400, done);
        shelf_answer(json!([
            i("umc.cmc.e1", "Episode", 600, false),
            i("umc.cmc.e2", "Episode", 600, true),
            i("umc.cmc.e3", "Episode", 2397, false),
            i("umc.cmc.3", "Movie", 2300, false),
            i("umc.cmc.e4", "Episode", 0, false),
        ]))
    });
    let d = dir("upnext");
    login(&d.0, USER);
    let mut c = catalog(&s, &d.0, no_refresh());
    c.allowed = |u| u.host_str() == Some("127.0.0.1");
    let c = Arc::new(c);
    let mut l = Loader::new(Sources::from([(ATV, c.clone() as Arc<dyn Source>)]), Arc::new(|| {}));
    let mut m = Model::new(&[ATV], Instant::now());
    settle(&mut m, &mut l);
    // In the place of the home answer, with the items of the shelf answer.
    assert_eq!(m.home.rows.iter().map(|r| (r.row.name.as_str(), r.row.context.as_str(), r.row.items.len())).collect::<Vec<_>>(), [("Alpha", CONTEXT, 1), ("Up", CONTINUE, 5)]);
    let cards = m.home.rows[1].row.items.clone();
    let bars: Vec<Option<f32>> = cards.iter().map(|t| m.card_progress(ATV, t, true, false).0.map(|p| p.0)).collect();
    assert_eq!(bars, [Some(0.25), None, Some(2397.0 / 2400.0), Some(2300.0 / 2400.0), None]);
    let start = |m: &mut Model, l: &mut Loader, card: &TitleRef| {
        m.open_details(ATV, card.clone(), Instant::now());
        settle(m, l);
        m.play_button(Instant::now());
        let req = m.play.take().unwrap();
        assert_eq!(req.id.id, card.id);
        let at = m.play_title(&req).start_s;
        m.back(Instant::now());
        at
    };
    // 2300 of 2400: not in the last 5 seconds.
    assert_eq!(cards.iter().map(|t| start(&mut m, &mut l, t)).collect::<Vec<_>>(), [600, 0, 0, 2300, 0]);
    // The same movie from another row.
    let other = m.home.rows[0].row.items[0].clone();
    assert_eq!((other.bookmark_s, start(&mut m, &mut l, &other)), (None, 2300));
    // An episode plays its own entry, without another request.
    let n = s.seen.lock().unwrap().len();
    assert!(c.open_title("umc.cmc.e1").is_err(), "the playlist is HTTP 404");
    assert_eq!(hls.requests("/umc.cmc.e1?").len(), 1);
    assert!(s.seen.lock().unwrap()[n..].iter().all(|q| !q.contains("/api/uts/")));
    assert_eq!(c.continue_watching().unwrap().unwrap().items, cards);
}

#[test]
fn start_in_the_last_seconds() {
    assert_eq!([2394, 2395, 2400, 3000].map(|at| start_s(Some(at), Some(2400))), [2394, 0, 0, 0]);
    assert_eq!((start_s(Some(600), None), start_s(None, Some(2400))), (600, 0));
}

/// 1 request with the parameters of the home page and the `ctx_` values of the shelf's address.
#[test]
fn up_next_request() {
    let d = dir("upnextreq");
    let s = up_next_service("http://127.0.0.1:1".into(), || shelf_answer(json!([])));
    let c = catalog(&s, &d.0, no_refresh());
    // Without a login: no request.
    c.home(20, 20).unwrap();
    assert!(s.requests(UP_NEXT).is_empty());
    login(&d.0, USER);
    // No item: no row.
    assert_eq!(c.home(20, 20).unwrap().rows.len(), 1);
    assert_eq!(c.continue_watching(), Ok(None));
    let q = s.requests(UP_NEXT);
    assert_eq!((q.len(), header(&q[0], "media-user-token")), (1, Some(USER)));
    let url = Url::parse(&s.base).unwrap().join(q[0].split(' ').nth(1).unwrap()).unwrap();
    let query: Vec<(String, String)> = url.query_pairs().into_owned().collect();
    assert_eq!(query.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), [&PARAMS[..], &UP_NEXT_PARAMS].concat());
    assert_eq!(query[PARAMS.len()..].iter().map(|(_, v)| v.as_str()).collect::<Vec<_>>(), ["b1", "c1", "s1"]);
}

/// A `ctx_` parameter that the shelf's address does not have is not sent.
#[test]
fn up_next_request_without_a_ctx() {
    for (tag, query, want) in [("upnextctx1", "ctx_cvs=c1&other=x", &["ctx_cvs"][..]), ("upnextctx0", "", &[])] {
        let d = dir(tag);
        login(&d.0, USER);
        let s = up_next_service_with("http://127.0.0.1:1".into(), query, account_tw, || shelf_answer(json!([])));
        catalog(&s, &d.0, no_refresh()).home(20, 20).unwrap();
        let q = s.requests(UP_NEXT);
        assert_eq!(q.len(), 1);
        let url = Url::parse(&s.base).unwrap().join(q[0].split(' ').nth(1).unwrap()).unwrap();
        assert_eq!(url.query_pairs().map(|(n, _)| n.into_owned()).collect::<Vec<_>>(), [&PARAMS[..], want].concat());
    }
}

/// A home without the shelf: no request for it.
#[test]
fn no_up_next_shelf_no_request() {
    let (s, d) = (serve(|_| account_tw()), dir("upnextnone"));
    login(&d.0, USER);
    let c = catalog(&s, &d.0, no_refresh());
    assert_eq!(c.home(20, 20).unwrap().rows.len(), 3);
    assert_eq!((s.requests(HOME).len(), s.requests(UP_NEXT).len()), (1, 0));
    assert_eq!(c.continue_watching(), Ok(None));
}

/// The login expires at the shelf request: the expired login, not a home without it.
#[test]
fn up_next_expired_login() {
    let d = dir("upnext401");
    login(&d.0, USER);
    let ok = Arc::new(AtomicBool::new(true));
    let good = ok.clone();
    let account = move || if good.load(Ordering::SeqCst) { account_tw() } else { (401, String::new()) };
    let s = up_next_service_with("http://127.0.0.1:1".into(), "", account, move || {
        ok.store(false, Ordering::SeqCst);
        (401, String::new())
    });
    let c = catalog(&s, &d.0, Box::new(|| anyhow::bail!("no update")));
    assert_eq!(c.home(20, 20).err(), Some(CatalogError::NotLoggedIn("appletv")));
    assert_eq!(s.requests(UP_NEXT).len(), 1);
}

/// Only the entry of the title itself is kept, never one that names another title. The show of
/// an episode is no other title.
#[test]
fn up_next_playable_of_another_title() {
    let d = dir("upnextother");
    login(&d.0, USER);
    let s = up_next_service("http://127.0.0.1:1".into(), || {
        let i = |id: &str, kind: &str, field: &str, named: &str| {
            let mut v = up_next_item("http://127.0.0.1:1", id, kind, 600, 2400, false);
            v["playable"][field] = json!(named);
            v
        };
        shelf_answer(json!([
            i("umc.cmc.3", "Movie", "canonicalId", "umc.cmc.9"),
            i("umc.cmc.4", "Movie", "canonicalId", "umc.cmc.4"),
            i("umc.cmc.e1", "Episode", "canonicalId", "umc.cmc.9"),
            i("umc.cmc.e2", "Episode", "canonicalId", "umc.cmc.e2"),
            i("umc.cmc.e3", "Episode", "showId", "umc.cmc.1"),
        ]))
    });
    let c = catalog(&s, &d.0, no_refresh());
    // The cards stay.
    assert_eq!(c.home(20, 20).unwrap().rows[1].items.len(), 5);
    let kept: HashSet<String> = c.lock().playables.keys().cloned().collect();
    assert_eq!(kept, ["umc.cmc.4", "umc.cmc.e2", "umc.cmc.e3"].map(String::from).into());
}

/// A failed shelf request does not take the home away: the items of the home answer stay.
#[test]
fn up_next_failure_keeps_the_home() {
    for (tag, status, body) in [("upnext500", 500, ""), ("upnextparse", 200, "{\"data\":{}}")] {
        let d = dir(tag);
        login(&d.0, USER);
        let s = up_next_service("http://127.0.0.1:1".into(), move || (status, body.into()));
        let h = catalog(&s, &d.0, no_refresh()).home(20, 20).unwrap();
        assert_eq!((h.rows.len(), h.rows[1].items[0].bookmark_s), (2, Some(1)), "{tag}");
    }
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
    assert_eq!(c.details("umc.cmc.1").unwrap().title, "guest one");
    login(&d.0, USER);
    // A page that was open is read again, with the login.
    assert_eq!(c.details("umc.cmc.1").unwrap().title, "account one");
    assert_eq!(c.row_op(&guest.rows[0], 0, 20, 20), Err(CatalogError::StaleRow));
    let h = c.home(20, 20).unwrap();
    assert!(h.rows.iter().flat_map(|r| &r.items).all(|t| t.title.starts_with("account ")));
    assert!(h.generation > guest.generation);
    assert!(s.requests(HOME)[1].contains("sf=143470"), "the region of the account");
    // The re-login screen does the same with `reload`.
    c.reload();
    assert_eq!(c.row_op(&h.rows[0], 0, 20, 20), Err(CatalogError::StaleRow));
    assert!(c.lock().playables.is_empty() && c.lock().session.is_none());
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
    // As `appletv_login::save`.
    let c = catalog(&s, &d.0, Box::new(move || {
        std::fs::write(at.join("tmp"), json!({"media-user-token": FRESH}).to_string()).unwrap();
        crate::disney_auth::rename_own(&at.join("tmp"), &at.join("cookies.json")).unwrap();
        Ok(Secret::new(FRESH))
    }));
    let old = std::time::SystemTime::now() - Duration::from_secs(100);
    std::fs::OpenOptions::new().write(true).open(c.login_file()).unwrap().set_modified(old).unwrap();
    let mut watch = crate::browse_profile::LoginWatch::new([(ATV, c.login_file())]);
    assert_eq!(c.home(20, 20).unwrap().rows.len(), 3);
    // APPLETV-DETAIL: the window does not take the update for a new login: no second home.
    assert!(watch.poll().is_empty());
    assert_eq!(s.requests(HOME).len(), 1);
    assert_eq!(header(&s.requests(HOME)[0], "media-user-token"), Some(FRESH));
}
