//! Apple TV playback tests with a local HTTP server and a fake CDM. All values are made up.
use super::*;
use crate::appletv_web::PARAMS;
use crate::appletv_auth::testutil::{header, jwt, now, NOW, PAGE};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::sync::Mutex;

const ID: &str = "umc.cmc.1abc";
const USER: &str = "fake-user-token";
const CERT: &[u8] = &[0x0a, 0x03, 1, 2, 3];
const VIDEO_LICENSE: &[u8] = b"video-license";
const AUDIO_LICENSE: &[u8] = b"audio-lic";

// ---------------------------------------------------------------- server

#[derive(Clone)]
struct Seen {
    head: String,
    body: String,
}

impl Seen {
    fn path(&self) -> &str {
        self.head.split(' ').nth(1).unwrap_or("")
    }
    fn header(&self, n: &str) -> Option<&str> {
        header(&self.head, n)
    }
    /// The one `streaming-keys` entry of an `fpsRequest`.
    fn key(&self) -> Value {
        let v: Value = serde_json::from_str(&self.body).unwrap();
        assert_eq!(v["streaming-request"]["version"], 1);
        let keys = v["streaming-request"]["streaming-keys"].as_array().unwrap();
        assert_eq!(keys.len(), 1);
        keys[0].clone()
    }
}

/// What the fake service answers.
#[derive(Clone)]
struct Fake {
    account: (u16, &'static str),
    page: (u16, String),
    /// `Set-Cookie` lines of the page and of the master playlist.
    page_cookies: Vec<String>,
    master_cookies: Vec<String>,
    movie_status: u16,
    cc: Option<&'static str>,
    master: String,
    media_status: u16,
    /// `status` for (video `start`, audio `start`, `stop`).
    status: (i64, i64, i64),
    license_http: u16,
    /// The audio `start`: no answer, or `status` 0 without a `license`.
    audio_hangs: bool,
    audio_no_license: bool,
    /// The status of `np/play/json`.
    now_playing: u16,
}

impl Default for Fake {
    fn default() -> Self {
        Fake {
            account: (200, r#"{"meta":{"subscription":{"storefront":"tw"}}}"#),
            page: (200, page(&PARAMS)),
            page_cookies: Vec::new(),
            master_cookies: Vec::new(),
            movie_status: 200,
            cc: Some("TW"),
            master: master(),
            media_status: 200,
            status: (0, 0, 0),
            license_http: 200,
            audio_hangs: false,
            audio_no_license: false,
            now_playing: 204,
        }
    }
}

struct Server {
    base: String,
    seen: Arc<Mutex<Vec<Seen>>>,
}

impl Fake {
    fn serve(self) -> Server {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let seen: Arc<Mutex<Vec<Seen>>> = Arc::default();
        let (log, b) = (seen.clone(), base.clone());
        std::thread::spawn(move || {
            for s in l.incoming() {
                let mut s = s.unwrap();
                let mut r = BufReader::new(s.try_clone().unwrap());
                let mut head = String::new();
                while r.read_line(&mut head).is_ok_and(|n| n > 2) {}
                let mut body = vec![0; header(&head, "content-length").map_or(0, |n| n.parse().unwrap())];
                r.read_exact(&mut body).unwrap();
                let q = Seen { head, body: String::from_utf8(body).unwrap() };
                let (status, extra, answer) = self.answer(&q, &b);
                let hangs = self.audio_hangs && q.path() == "/fps" && q.key()["lease-action"] == "start" && q.key()["uri"] == key_uri(7);
                log.lock().unwrap().push(q);
                if hangs {
                    // The connection stays open without an answer; the next request is served.
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_secs(20));
                        drop(s);
                    });
                    continue;
                }
                let extra: String = extra.iter().map(|l| format!("{l}\r\n")).collect();
                let _ = write!(s, "HTTP/1.1 {status} X\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n", answer.len());
                let _ = s.write_all(&answer);
            }
        });
        Server { base, seen }
    }

    fn answer(&self, q: &Seen, base: &str) -> (u16, Vec<String>, Vec<u8>) {
        let path = q.path().split('?').next().unwrap();
        let set = |c: &[String]| c.iter().map(|c| format!("Set-Cookie: {c}")).collect::<Vec<_>>();
        let ok = |b: &str| (200, Vec::new(), b.as_bytes().to_vec());
        match path {
            "/" => ok(PAGE),
            "/assets/a.js" => ok("let a=1;"),
            "/assets/b.js" => ok(&format!("t=\"{}\"", jwt(NOW + 100))),
            "/v1/me/account" => (self.account.0, Vec::new(), self.account.1.into()),
            "/api/uts/v3/movies/umc.cmc.1abc" => (self.movie_status, Vec::new(), movie(base, self.cc).to_string().into_bytes()),
            "/api/uts/v3/contents/play-metadata/vod" => ok(r#"{"data":{"nowPlayingPassThrough":"FAKE-PASS"}}"#),
            "/api/np/play/json" => (self.now_playing, Vec::new(), Vec::new()),
            "/hls/playlist.m3u8" => (200, set(&self.master_cookies), self.master.clone().into_bytes()),
            "/cert" => (200, Vec::new(), CERT.to_vec()),
            "/fps" => {
                let k = q.key();
                let audio = k["uri"] == key_uri(7);
                let start = k["lease-action"] == "start";
                let status = if !start { self.status.2 } else if audio { self.status.1 } else { self.status.0 };
                let mut a = json!({"id": k["id"], "status": status});
                if start && status == 0 && !(audio && self.audio_no_license) {
                    a["license"] = json!(B64.encode(if audio { AUDIO_LICENSE } else { VIDEO_LICENSE }));
                    a["renew-after"] = json!(1);
                }
                (self.license_http, Vec::new(), json!({"streaming-response": {"version": 1, "streaming-keys": [a]}}).to_string().into_bytes())
            }
            p if p.starts_with("/tw/movie/") && self.page.0 == 302 && !p.contains("/new/") => (302, vec![format!("Location: {}", self.page.1)], Vec::new()),
            p if p.starts_with("/tw/movie/") => (if self.page.0 == 302 { 200 } else { self.page.0 }, set(&self.page_cookies), if self.page.0 == 302 { page(&PARAMS) } else { self.page.1.clone() }.into_bytes()),
            p if p.starts_with("/sub/v") => (self.media_status, Vec::new(), media(3).into_bytes()),
            p if p.starts_with("/sub/other-key") => (self.media_status, Vec::new(), media(8).into_bytes()),
            p if p.starts_with("/sub/a") => (self.media_status, Vec::new(), media(7).into_bytes()),
            _ => (404, Vec::new(), Vec::new()),
        }
    }
}

impl Server {
    fn requests(&self, part: &str) -> Vec<Seen> {
        self.seen.lock().unwrap().iter().filter(|q| q.path().contains(part)).cloned().collect()
    }

    fn open_movie(&self, dir: &Path) -> Result<(AppleLicense, Tracks)> {
        let s = self.service();
        let client = Client::for_test(&self.base, now);
        let c = appletv_login::load(dir).unwrap();
        // `Service::open` gives a boxed provider; the steps again for the provider itself.
        let source = s.open(&client, dir, &movie_ref(), &mut || bail!("no update"))?.source;
        assert_eq!((source.name.as_str(), source.pssh.clone()), (ID, pssh(3)));
        let m = hls::parse_master(&master(), &format!("{}/hls/playlist.m3u8", self.base))?;
        let (t, kept) = s.tracks(m, &master(), Vec::new(), PlaylistCookies::from_login(&c))?;
        let a = api_assets(&movie(&self.base, Some("TW")), |_| true)?;
        Ok((AppleLicense::new(&a, client.headers(&c.user_token())?.license(), &t.keys, t.audio_key, kept), t))
    }

    fn open(&self, dir: &Path) -> Result<Source> {
        Ok(self.service().open(&Client::for_test(&self.base, now), dir, &movie_ref(), &mut || bail!("no update"))?.source)
    }

    fn service(&self) -> Service {
        Service { web: Url::parse(&self.base).unwrap(), allowed: |u| u.host_str() == Some("127.0.0.1") }
    }
}

fn movie_ref() -> Movie {
    // The region of the user's URL is another one than that of the account.
    parse_url(&Url::parse("https://tv.apple.com/us/movie/a-name/umc.cmc.1abc").unwrap()).unwrap().unwrap()
}

// ---------------------------------------------------------------- fake answers

/// A page whose JSON has `names`, each with the value `val-<name>`.
fn page(names: &[&str]) -> String {
    let p: serde_json::Map<String, Value> = names.iter().map(|n| (n.to_string(), json!(format!("val-{n}")))).collect();
    let data = json!([{"intent": {"v": 1}}, {"data": {"config": {"params": p}}}]);
    format!("<html><script>window.x = 1;</script><script type=\"application/json\" id=\"d\">{data}</script></html>")
}

fn movie(base: &str, cc: Option<&str>) -> Value {
    let cc = cc.map_or(String::new(), |c| format!("&cc={c}"));
    let asset = |file: &str| {
        json!({"assets": {
            "hlsUrl": format!("{base}/hls/{file}?id=SECRETQUERY{cc}"),
            "wideVineCertificateUrl": format!("{base}/cert"),
            "fpsKeyServerUrl": format!("{base}/fps"),
            "fpsKeyServerQueryParameters": {"adamId": "1234567890", "svcId": "tvs.vds.0000", "isExternal": true},
        }})
    };
    json!({"data": {"playables": {"a.other:1": asset("wrong.m3u8"), "tvs.sbd.4000:X:1": asset("playlist.m3u8")}}})
}

fn pssh(n: u8) -> Vec<u8> {
    let mut b = vec![0, 0, 0, 56];
    b.extend(b"pssh");
    b.extend([0; 4]);
    b.extend(WIDEVINE_ID);
    b.extend([0, 0, 0, 24]);
    b.extend([0x12, 16]);
    b.extend([n; 16]);
    b.extend([0x48, 0xf3, 0xc6, 0x89, 0x9b, 0x06]); // protection scheme `cbcs`
    b
}

/// `base64` is not the last parameter of the media type here.
fn key_uri(n: u8) -> String {
    format!("data:text/plain;base64;keyInfo=k{n},{}", B64.encode(pssh(n)))
}

/// A media playlist with the FairPlay, PlayReady and Widevine keys of key `n`.
fn media(n: u8) -> String {
    format!(
        "#EXTM3U\n#EXT-X-TARGETDURATION:6\n#EXT-X-KEY:METHOD=SAMPLE-AES,URI=\"skd://x\",KEYFORMAT=\"com.apple.streamingkeydelivery\"\n\
         #EXT-X-KEY:METHOD=SAMPLE-AES,URI=\"data:text/plain;base64,AAAA\",KEYFORMAT=\"com.microsoft.playready\"\n\
         #EXT-X-KEY:METHOD=SAMPLE-AES,URI=\"{}\",KEYFORMAT=\"{}\"\n#EXT-X-MAP:URI=\"i.mp4\"\n#EXTINF:6,\n1.m4s\n#EXT-X-ENDLIST\n",
        key_uri(n),
        hls::WIDEVINE_KEYFORMAT
    )
}

/// 459 variants as in APPLETV-OBS4 sections 2.4 and 2.5: 99 `NONE`, 108 `TYPE-0`, 252 `TYPE-1`.
fn master() -> String {
    let mut m = "#EXTM3U\n".to_string();
    for (g, c) in [("aac", "2"), ("ac3", "6")] {
        for (lang, default) in [("en", "YES"), ("fr", "NO")] {
            m += &format!("#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"{g}\",LANGUAGE=\"{lang}\",NAME=\"{lang}\",DEFAULT={default},CHANNELS=\"{c}\",URI=\"/sub/a-{g}-{lang}.m3u8\"\n");
        }
    }
    m += "#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"aac\",LANGUAGE=\"ja\",NAME=\"ja\",CHANNELS=\"2\",URI=\"/sub/other-key.m3u8\"\n";
    let mut add = |n: usize, hdcp: &str, sets: &[(&str, &str)]| {
        for i in 0..n {
            let (codec, size) = sets[i % sets.len()];
            let (audio, group) = if (i / sets.len()).is_multiple_of(2) { ("mp4a.40.2", "aac") } else { ("ac-3", "ac3") };
            m += &format!(
                "#EXT-X-STREAM-INF:ALLOWED-CPC=\"com.widevine.alpha:X\",AUDIO=\"{group}\",BANDWIDTH={},CODECS=\"{codec},{audio}\",HDCP-LEVEL={hdcp},RESOLUTION={size}\n/sub/v-{codec}-{size}-{hdcp}.m3u8?i={i}\n",
                1000 + i
            );
        }
    };
    add(99, "NONE", &[("avc1.640028", "508x254"), ("avc1.640028", "864x432"), ("hvc1.2.4.L123", "864x432"), ("avc1.64001f", "676x338")]);
    add(108, "TYPE-0", &[("avc1.640028", "1920x960"), ("hvc1.2.4.L123", "1920x960"), ("avc1.640028", "1084x542")]);
    add(252, "TYPE-1", &[("hvc1.2.4.L123", "3840x1920"), ("dvh1.05.06", "3840x1920"), ("dvh1.05.01", "864x432")]);
    m
}

// ---------------------------------------------------------------- login data, fake CDM

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Login data with the user token and `names`, each with the value `login-<name>`.
fn login(tag: &str, names: &[&str]) -> Dir {
    let d = std::env::temp_dir().join(format!("omniplay-atvplay-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let mut m = serde_json::Map::from_iter([("media-user-token".to_string(), json!(USER))]);
    m.extend(names.iter().map(|n| (n.to_string(), json!(format!("login-{n}")))));
    std::fs::write(d.join("cookies.json"), Value::Object(m).to_string()).unwrap();
    Dir(d)
}

/// Sessions are numbers; the challenge is `challenge-<number>`.
#[derive(Default)]
struct FakeCdm {
    calls: Vec<String>,
    psshs: Vec<Vec<u8>>,
    cert: Vec<u8>,
    open: Vec<usize>,
    fail_update: bool,
    keys: Vec<(Vec<u8>, u32)>,
    /// The key of this session gets the status 2, not usable.
    not_usable: Option<usize>,
}

impl Sessions for FakeCdm {
    type Id = usize;
    fn certificate(&mut self, cert: &[u8]) -> Result<()> {
        self.cert = cert.to_vec();
        Ok(())
    }
    fn open(&mut self, pssh: &[u8]) -> Result<(usize, Vec<u8>)> {
        self.psshs.push(pssh.to_vec());
        let id = self.psshs.len();
        self.open.push(id);
        self.calls.push(format!("open {id}"));
        Ok((id, format!("challenge-{id}").into_bytes()))
    }
    fn update(&mut self, id: &usize, license: &[u8]) -> Result<()> {
        self.calls.push(format!("update {id} {}", String::from_utf8_lossy(license)));
        if self.fail_update {
            bail!("rejected");
        }
        let status = if self.not_usable == Some(*id) { 2 } else { cdm::KEY_USABLE };
        self.keys.push((vec![self.psshs[id - 1][40]; 16], status));
        Ok(())
    }
    fn keys(&self) -> Vec<(Vec<u8>, u32)> {
        self.keys.clone()
    }
    fn close(&mut self, id: &usize) -> Result<()> {
        self.open.retain(|o| o != id);
        self.calls.push(format!("close {id}"));
        Ok(())
    }
    fn close_all(&mut self) -> Result<usize> {
        self.calls.push("close_all".into());
        Ok(std::mem::take(&mut self.open).len())
    }
}

fn err(r: Result<impl Sized>) -> String {
    format!("{:#}", r.err().expect("an error"))
}

// ---------------------------------------------------------------- URL and page

#[test]
fn urls() {
    let p = |u: &str| parse_url(&Url::parse(u).unwrap());
    let m = p("https://tv.apple.com/tw/movie/%E5%BD%B1/umc.cmc.1abc?x=1").unwrap().unwrap();
    assert_eq!((m.name.as_str(), m.id.as_str(), m.ctx_agid), ("%E5%BD%B1", ID, None));
    let ctx = |q: &str| p(&format!("https://tv.apple.com/tw/movie/a/umc.cmc.1abc?{q}")).unwrap().unwrap().ctx_agid;
    assert_eq!(ctx("x=1&ctx_agid=123456a7&y=2").as_deref(), Some("123456a7"));
    assert_eq!(ctx("ctx_agid="), None);
    for k in ["episode", "show"] {
        assert_eq!(p(&format!("https://tv.apple.com/tw/{k}/a/umc.cmc.1abc")), Some(Err(MOVIE_ONLY)));
    }
    for u in ["https://tv.apple.com/tw/movie/a/umc.cmc.a%2Fb", "https://tv.apple.com/movie/a/umc.cmc.1abc", "https://x.tv.apple.com/tw/movie/a/umc.cmc.1abc"] {
        assert_eq!(p(u), None, "{u}");
    }
}

#[test]
fn page_parameters() {
    let all = page_params(&page(&PARAMS)).unwrap();
    assert_eq!(all.iter().map(|(n, _)| *n).collect::<Vec<_>>(), PARAMS);
    // The object with all names wins over the other `v` of the page.
    assert_eq!(all[6].1, "val-v");
    // 1 missing: an error with the name and without a value.
    let e = err(page_params(&page(&PARAMS[..6]).replace("\"v\":1", "\"w\":1")));
    assert!(e.contains("（v）") && !e.contains("val-"), "{e}");
    // In 2 objects: each name with 1 value. A name with 2 values is not a guess.
    let two = |v: &str| format!("<script>a={{\"sf\":143470,\"caller\":\"c\",\"pfm\":\"p\",\"v\":\"1\"}};</script><script>{{\"utscf\":\"u\",\"utsk\":\"k\",\"locale\":\"l\",\"b\":{{\"v\":\"{v}\"}}}}</script>");
    assert_eq!(page_params(&two("1")).unwrap()[3], ("sf", "143470".to_string()));
    assert!(err(page_params(&two("2"))).contains("（v）"));
}

/// Without login data nothing is sent.
#[test]
fn not_logged_in() {
    let s = Fake::default().serve();
    assert_eq!(err(s.open(Path::new("/nonexistent/omniplay-test"))), NOT_LOGGED_IN);
    assert!(s.seen.lock().unwrap().is_empty());
}

// ---------------------------------------------------------------- open

/// REQ-ATV-010, 011 (b), 021: the region of the account, the headers and cookies per request.
#[test]
fn requests_of_open() {
    let d = login("open", &["cmrc_shld_mk_ck", "geo", "itspod", "vrep", "itua"]);
    let s = Fake::default().serve();
    let source = s.open(&d.0).unwrap();
    let bearer = format!("Bearer {}", jwt(NOW + 100));

    let page = &s.requests("/movie/")[0];
    assert_eq!(page.path(), "/tw/movie/a-name/umc.cmc.1abc");
    let api = &s.requests("/api/uts/")[0];
    for n in PARAMS {
        assert!(api.path().contains(&format!("{n}=val-{n}")), "{n}");
    }
    for q in [page, api] {
        assert!(q.header("cookie").unwrap().contains("itua=login-itua"));
        assert!(q.header("origin").is_none());
    }
    // APPLETV-OBS7: the page has only cookies, the API has the 2 tokens too.
    assert!(page.header("authorization").is_none() && page.header("media-user-token").is_none());
    assert!(api.header("authorization") == Some(&bearer) && api.header("media-user-token") == Some(USER));
    assert!(!api.path().contains("ctx_agid"));
    let master = &s.requests("/hls/playlist.m3u8")[0];
    assert!(master.path().ends_with("&cc=TW"));
    assert!(master.header("cookie").is_none());
    assert!(master.header("authorization") == Some(&bearer) && master.header("media-user-token") == Some(USER));

    let subs = s.requests("/sub/");
    assert_eq!(subs.len(), 4, "video, en, fr, ja");
    for q in &subs {
        assert_eq!(q.header("cookie"), Some("cmrc_shld_mk_ck=login-cmrc_shld_mk_ck; geo=login-geo; itspod=login-itspod; vrep=login-vrep"));
        assert!(q.header("authorization").is_none() && q.header("media-user-token").is_none());
    }
    // REQ-ATV-030: nothing plays yet, so no request of the viewing progress. No license before the engine asks.
    for part in ["np/play", "player-tabs", "play-metadata", "/fps", "/cert"] {
        assert!(s.requests(part).is_empty(), "{part}");
    }
    // The engine reads the chosen playlists from memory while the provider lives.
    let a = ureq::agent();
    assert_eq!(hls::fetch_text(&a, &source.video.url).unwrap(), media(3));
    assert_eq!(s.requests("/sub/").len(), 4);
    let url = source.video.url.clone();
    drop(source);
    hls::fetch_text(&a, &url).unwrap();
    assert_eq!(s.requests("/sub/").len(), 5);
}

/// APPLETV-OBS8 section 1: the header names of the movie page. Of its 15 names, only `if-none-match`
/// is not sent (no stored page).
#[test]
fn page_request_headers() {
    let d = login("pagehead", &["itua"]);
    // The page after a redirect gets the same headers.
    let s = Fake { page: (302, "/tw/movie/new/umc.cmc.1abc".into()), ..Fake::default() }.serve();
    s.open(&d.0).unwrap();
    let pages = s.requests("/tw/movie/");
    assert_eq!(pages.len(), 2);
    for q in &pages {
        // `host` and `connection` are HTTP/1.1 itself.
        let mut names: Vec<String> = q.head.lines().skip(1).filter_map(|l| l.split_once(':')).map(|(k, _)| k.to_ascii_lowercase()).filter(|k| k != "host" && k != "connection").collect();
        names.sort();
        assert_eq!(
            names,
            [
                "accept", "accept-encoding", "accept-language", "cookie", "priority", "sec-ch-ua", "sec-ch-ua-mobile", "sec-ch-ua-platform", "sec-fetch-dest",
                "sec-fetch-mode", "sec-fetch-site", "sec-fetch-user", "upgrade-insecure-requests", "user-agent",
            ]
        );
        assert!(q.header("accept").unwrap().starts_with("text/html,"));
        assert_eq!(q.header("sec-ch-ua"), Some(web_ua::sec_ch_ua()));
        for (k, v) in [("sec-fetch-dest", "document"), ("sec-fetch-mode", "navigate"), ("sec-fetch-site", "none"), ("sec-fetch-user", "?1"), ("upgrade-insecure-requests", "1")] {
            assert_eq!(q.header(k), Some(v), "{k}");
        }
        for (k, v) in crate::appletv_auth::browser_headers().into_iter().filter(|(k, _)| *k != "accept") {
            assert_eq!(q.header(k), Some(v.as_str()), "{k}");
        }
    }
    // The other requests stay as they were.
    let api = &s.requests("/api/uts/")[0];
    assert_eq!(api.header("accept"), Some("*/*"));
    assert!(api.header("sec-fetch-dest").is_none() && api.header("referer").is_some());
}

/// A page with the parameters and `docs` in a script after some program text.
fn page_with(docs: &Value) -> String {
    page(&PARAMS) + &format!("<script>if (a[0]) {{ b(); }} x.y({{}}, {docs});</script>")
}

/// The channel's entry of `movie` with `more` fields.
fn entry(base: &str, more: Value) -> Value {
    let mut p = movie(base, Some("TW"))["data"]["playables"]["tvs.sbd.4000:X:1"].clone();
    p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    p
}

/// APPLETV-OBS7: the assets are in the movie page, so the API gets no request.
#[test]
fn assets_from_page() {
    let d = login("frompage", &[]);
    // The page is made before its server has an address: the playlists are on another server.
    let files = Fake::default().serve();
    let list = json!({"tvs.sbd.4000:X:1": entry(&files.base, json!({}))});
    let named = json!([entry(&files.base, json!({"id": "tvs.sbd.4000:X:1", "canonicalId": ID}))]);
    let by_content = page_with(&json!([{"data": {"content": {"id": ID}, "playables": list}}]));
    for html in [
        // The parameters of the API are not necessary.
        by_content.replace("sf", "no"),
        by_content,
        page_with(&json!({"id": ID, "playables": list})),
        page_with(&json!({"a": {"playables": named}})),
    ] {
        let s = Fake { page: (200, html.clone()), ..Fake::default() }.serve();
        s.open(&d.0).unwrap();
        assert!(s.requests("/api/uts/").is_empty());
        assert!(!files.requests("/hls/playlist.m3u8").is_empty());
        let (a, from) = s.service().find_assets(&ureq::agent(), &movie_ref(), &html, &Vec::new()).unwrap();
        assert_eq!((a.hls.as_str(), from), (format!("{}/hls/playlist.m3u8?id=SECRETQUERY&cc=TW", files.base).as_str(), "page"));
    }
}

/// No assets in the page: the API, with `ctx_agid` only when the URL of the user has it.
#[test]
fn assets_from_api() {
    let s = Fake::default().serve();
    let mut m = movie_ref();
    for ctx in [None, Some("123456a7")] {
        m.ctx_agid = ctx.map(String::from);
        let (_, from) = s.service().find_assets(&ureq::agent(), &m, &page(&PARAMS), &Vec::new()).unwrap();
        assert_eq!(from, "api");
        let q = s.requests("/api/uts/").pop().unwrap();
        assert_eq!(q.path().contains("&ctx_agid=123456a7"), ctx.is_some());
        assert_eq!(q.path().contains("ctx_agid"), ctx.is_some());
    }
}

/// `playables` of another title, or of no known title, are not taken from the page.
#[test]
fn assets_of_another_title() {
    let other = "umc.cmc.2def";
    let b = "http://127.0.0.1:1";
    let none = |docs: Value| page_assets(&page_with(&docs), ID, |_| true).is_none();
    let list = json!({"tvs.sbd.4000:Y:1": entry(b, json!({}))});
    assert!(none(json!({"content": {"id": other}, "playables": list})));
    assert!(none(json!({"playables": list, "x": {"id": ID}})));
    // The entry names its title: it wins over the object around it.
    assert!(none(json!({"content": {"id": ID}, "playables": [entry(b, json!({"canonicalId": other}))]})));
    // This movie, but without a playlist.
    assert!(none(json!({"id": ID, "playables": {"tvs.sbd.4000:Y:1": {"canonicalId": ID}}})));
    let both = json!({"playables": [entry("http://127.0.0.1:2", json!({"canonicalId": other})), entry(b, json!({"canonicalId": ID}))]});
    let a = page_assets(&page_with(&both), ID, |_| true).unwrap().unwrap();
    assert_eq!(a.hls.port(), Some(1));
}

/// REQ-ATV-022: the largest `avc1` with `HDCP-LEVEL=NONE` and AAC of 459 variants.
#[test]
fn track_choice() {
    let d = login("tracks", &[]);
    let s = Fake::default().serve();
    let m = hls::parse_master(&master(), B).unwrap();
    assert_eq!(m.variants.len(), 459);
    let source = s.open(&d.0).unwrap();
    assert!(source.video.url.contains("/sub/v-avc1.640028-864x432-NONE.m3u8"), "{}", source.video.url);
    // `ja` has a key without a license, so it is not offered.
    let audio: Vec<_> = source.audio.iter().map(|a| a.lang.as_str()).collect();
    assert_eq!(audio, ["en", "fr"]);
    assert!(source.audio[0].track.url.contains("/sub/a-aac-en"));

    for master in [master().replace("HDCP-LEVEL=NONE,", "HDCP-LEVEL=TYPE-0,"), master().replace("HDCP-LEVEL=NONE,", ""), master().replace("avc1", "hvc1")] {
        let s = Fake { master, ..Fake::default() }.serve();
        assert_eq!(err(s.open(&d.0)), NO_QUALITY);
        assert!(s.requests("/sub/").is_empty());
    }
}
const B: &str = "https://example.invalid/m.m3u8";

/// REQ-ATV-041: the entry point of the browse window: the playlist of the entry, no page and no
/// catalog request; the cookies of the pages read before.
#[test]
fn playable_of_the_catalog() {
    let d = login("playable", &["geo"]);
    let s = Fake::default().serve();
    let v = movie(&s.base, Some("TW"));
    let list = playables(v.pointer("/data/playables"));
    let set_cookie = [(Url::parse(&s.base).unwrap(), vec!["vrep=from-page; Path=/".to_string()])];
    let p = Playable { id: "umc.cmc.2ep", entry: choose(&list).unwrap(), set_cookie: &set_cookie, params: &[] };
    let client = Client::for_test(&s.base, now);
    let source = open_playable(&client, &d.0, &p, |u| u.host_str() == Some("127.0.0.1"), &mut || bail!("no update")).unwrap().source;
    assert_eq!((source.name.as_str(), source.pssh.clone()), ("umc.cmc.2ep", pssh(3)));
    assert!(s.requests("/movie").is_empty() && s.requests("/api/uts/").is_empty() && s.requests("/fps").is_empty());
    let master = &s.requests("/hls/")[0];
    assert!(master.path().starts_with("/hls/playlist.m3u8?") && master.header("cookie").is_none());
    assert_eq!(s.requests("/sub/")[0].header("cookie"), Some("geo=login-geo; vrep=from-page"));
    // Hosts of others get nothing.
    assert_eq!(err(open_playable(&client, &d.0, &p, service_host, &mut || bail!("no update"))), GENERAL);
}

/// REQ-ATV-010 (3), 011 (a): no region or another region ends the open.
#[test]
fn region_errors() {
    let d = login("region", &[]);
    let s = Fake { account: (500, ""), ..Fake::default() }.serve();
    let e = err(s.open(&d.0));
    assert!(e.starts_with("讀不到帳號的地區") && !e.contains("US"), "{e}");
    assert!(s.requests("/movie").is_empty() && s.requests("/fps").is_empty());

    let s = Fake { cc: Some("US"), ..Fake::default() }.serve();
    assert!(err(s.open(&d.0)).contains("地區不同"));
    assert!(s.requests("/hls/").is_empty());

    let s = Fake { cc: None, ..Fake::default() }.serve();
    s.open(&d.0).unwrap();
    assert!(s.requests("/hls/")[0].path().ends_with("&cc=TW"));
}

/// REQ-ATV-011 (b): the region does not have the title. A redirect stays on the title.
#[test]
fn title_not_in_region() {
    let d = login("notin", &[]);
    let fakes = [
        Fake { page: (404, String::new()), ..Fake::default() },
        Fake { page: (302, "/tw".into()), ..Fake::default() },
        Fake { page: (302, "/us/movie/new/umc.cmc.1abc".into()), ..Fake::default() },
        Fake { movie_status: 404, ..Fake::default() },
    ];
    for f in fakes {
        let s = f.serve();
        assert_eq!(err(s.open(&d.0)), NOT_IN_REGION);
        assert!(s.requests("/hls/").is_empty());
    }
    let s = Fake { page: (302, "/tw/movie/new/umc.cmc.1abc".into()), ..Fake::default() }.serve();
    s.open(&d.0).unwrap();
    let s = Fake { page: (302, "https://example.invalid/tw/movie/new/umc.cmc.1abc".into()), ..Fake::default() }.serve();
    assert!(err(s.open(&d.0)).contains("another site"));
}

/// Addition 2 of the lead: `Set-Cookie` of the page and the master playlist, in memory only.
#[test]
fn playlist_cookies_from_answers() {
    let d = login("setcookie", &["geo"]);
    let before = std::fs::read(d.0.join("cookies.json")).unwrap();
    let f = Fake {
        page_cookies: vec!["vrep=from-page; Path=/; Secure".into(), "myacinfo=other; Path=/".into()],
        master_cookies: vec!["geo=from-master; Path=/".into(), "itspod=wrong-domain; Domain=.example.invalid".into(), "cmrc_shld_mk_ck=gone; Max-Age=0".into()],
        ..Fake::default()
    };
    let s = f.serve();
    s.open(&d.0).unwrap();
    for q in s.requests("/sub/") {
        assert_eq!(q.header("cookie"), Some("geo=from-master; vrep=from-page"));
    }
    assert_eq!(std::fs::read(d.0.join("cookies.json")).unwrap(), before);

    // None of the 4: the requests go out without a cookie.
    let d = login("nocookie", &[]);
    let s = Fake::default().serve();
    s.open(&d.0).unwrap();
    assert!(s.requests("/sub/").iter().all(|q| q.header("cookie").is_none()));
}

#[test]
fn cookie_domains() {
    let mut c = PlaylistCookies(Vec::new());
    c.take(&Url::parse("https://tv.apple.com/x").unwrap(), &["geo=a; domain=.apple.com".into(), "vrep=b".into(), "itspod=c; Domain=itunes.apple.com".into()]);
    assert_eq!(c.count(), 2);
    assert_eq!(c.header("play-edge.itunes.apple.com").as_deref(), Some("geo=a"));
    assert_eq!(c.header("tv.apple.com").as_deref(), Some("geo=a; vrep=b"));
    assert_eq!(c.header("evilapple.com"), None);
}

#[test]
fn playlist_refused() {
    let d = login("refused", &[]);
    let s = Fake { media_status: 403, ..Fake::default() }.serve();
    let e = err(s.open(&d.0));
    assert!(e.contains("服務拒絕了播放清單（HTTP 403）") && !e.contains("登入"), "{e}");
}

/// Tokens and cookies go only to HTTPS hosts of the service.
#[test]
fn allowed_hosts() {
    let ok = |u: &str| service_host(&Url::parse(u).unwrap());
    assert!(ok("https://play-edge.itunes.apple.com/x") && ok("https://tv.apple.com/"));
    assert!(!ok("http://tv.apple.com/") && !ok("https://apple.com.example.com/") && !ok("https://evilapple.com/"));
    assert!(api_assets(&movie("https://example.invalid", None), service_host).is_err());
}

// ---------------------------------------------------------------- license and release

fn licensed(tag: &str, f: Fake) -> (Server, AppleLicense, FakeCdm, Dir) {
    let d = login(tag, &[]);
    let s = f.serve();
    let (l, _) = s.open_movie(&d.0).unwrap();
    (s, l, FakeCdm::default(), d)
}

/// REQ-ATV-023 (1)-(4), 025 (1), 026, 027 (1).
#[test]
fn license_and_release() {
    let (s, mut l, mut c, _d) = licensed("license", Fake::default());
    l.start(&mut c).unwrap();
    assert_eq!(c.cert, CERT);
    assert_eq!(c.psshs, [pssh(3), pssh(7)]);
    // Installed only after both answers.
    assert_eq!(c.calls, ["open 1", "open 2", "update 1 video-license", "update 2 audio-lic"]);
    let q = s.requests("/fps");
    assert_eq!(q.len(), 2);
    for (i, (q, key)) in q.iter().zip([3, 7]).enumerate() {
        let want = json!({
            "id": i + 1, "lease-action": "start", "challenge": B64.encode(format!("challenge-{}", i + 1)), "uri": key_uri(key),
            "key-system": "com.widevine.alpha", "adamId": "1234567890", "svcId": "tvs.vds.0000", "isExternal": true,
        });
        assert_eq!(q.key(), want);
        assert!(q.header("x-apple-music-user-token") == Some(USER) && q.header("authorization").is_some());
        assert_eq!((q.header("x-apple-renewal"), q.header("content-type")), (Some("true"), Some("application/json")));
        assert!(q.header("cookie").is_none() && q.header("media-user-token").is_none());
    }
    let cert = &s.requests("/cert")[0];
    for n in ["cookie", "authorization", "x-apple-music-user-token", "x-apple-renewal", "content-type"] {
        assert!(cert.header(n).is_none(), "{n}");
    }
    let bytes = VIDEO_LICENSE.len() + AUDIO_LICENSE.len();
    assert_eq!(l.lines, ["[appletv] license requested".to_string(), format!("[appletv] license {bytes} bytes")]);

    c.calls.clear();
    assert!(l.end(&mut c));
    let q = s.requests("/fps");
    assert_eq!(q.len(), 3, "1 stop, and no second start");
    let k = q[2].key();
    assert_eq!((k["lease-action"].as_str(), k["id"].as_u64(), &k["uri"]), (Some("stop"), Some(3), &json!(key_uri(7))));
    assert_eq!(c.calls, ["open 3", "close 3", "close_all"]);
    assert!(c.open.is_empty());
    assert_eq!(l.lines[2..], ["[appletv] license released"]);
    assert!(l.kept.is_none(), "the playlist texts are gone after the release");
    // Once only.
    assert!(l.end(&mut c));
    assert_eq!((s.requests("/fps").len(), c.calls.len(), l.lines.len()), (3, 3, 3));
}

/// REQ-ATV-025 (2): a refused `stop`.
#[test]
fn refused_release() {
    let (_s, mut l, mut c, _d) = licensed("stop", Fake { status: (0, 0, -1002), ..Fake::default() });
    l.start(&mut c).unwrap();
    assert!(!l.end(&mut c));
    assert!(c.open.is_empty());
    assert_eq!(l.lines.last().unwrap(), "[appletv] sessions closed n=2");
    assert!(!l.lines.iter().any(|x| x.contains("license released")));
    assert!(l.lines.iter().any(|x| x == "[appletv] release: 停止時服務沒有確認釋放播放授權（代碼 -1002）"), "{:?}", l.lines);
    assert!(!l.lines.iter().any(|x| x.contains("沒有發出播放授權")), "{:?}", l.lines);
}

/// The `fpsRequest`s so far: (`lease-action`, `uri`).
fn actions(s: &Server) -> Vec<(String, String)> {
    let text = |v: &Value| v.as_str().unwrap().to_string();
    s.requests("/fps").iter().map(|q| (text(&q.key()["lease-action"]), text(&q.key()["uri"]))).collect()
}

fn both_starts_and_stop() -> [(String, String); 3] {
    [("start".into(), key_uri(3)), ("start".into(), key_uri(7)), ("stop".into(), key_uri(7))]
}

/// The service can have given the audio license when its answer does not arrive or has none.
#[test]
fn audio_start_without_a_license_releases() {
    for (tag, f) in [("hang", Fake { audio_hangs: true, ..Fake::default() }), ("none", Fake { audio_no_license: true, ..Fake::default() })] {
        let (s, mut l, mut c, _d) = licensed(tag, f);
        l.agent = agent(Duration::from_secs(1)).build();
        assert_eq!(err(l.start(&mut c)), LICENSE_GENERAL, "{tag}");
        assert_eq!(actions(&s), both_starts_and_stop(), "{tag}");
        // No `license <N> bytes`.
        assert_eq!(l.lines, ["[appletv] license requested", "[appletv] license released"], "{tag}");
        assert!(c.open.is_empty(), "{tag}");
    }
}

/// Nothing was asked for: no `license requested` and no `stop`.
#[test]
fn no_start_no_stop() {
    let (s, mut l, mut c, _d) = licensed("nostart", Fake::default());
    assert!(!l.end(&mut c));
    assert_eq!(actions(&s), []);
    assert_eq!(l.lines, ["[appletv] sessions closed n=0"]);
}

/// Each of the 2 keys must be usable.
#[test]
fn partial_license_releases() {
    for id in [1, 2] {
        let (s, mut l, mut c, _d) = licensed(&format!("partial{id}"), Fake::default());
        c.not_usable = Some(id);
        assert_eq!(err(l.start(&mut c)), LICENSE_PARTIAL);
        assert_eq!(actions(&s), both_starts_and_stop());
        assert_eq!(l.lines.last().unwrap(), "[appletv] license released");
    }
}

#[test]
fn usable_keys() {
    assert_eq!(pssh_key_id(&pssh(7)), Some(&[7; 16][..]));
    let mut with_algorithm = pssh(7);
    with_algorithm.splice(32..32, [0x08, 1]);
    assert_eq!(pssh_key_id(&with_algorithm), Some(&[7; 16][..]));
    assert_eq!(pssh_key_id(&pssh(7)[..40]), None);
    // Long enough, but the first field is another one (tag 0x1a).
    let mut other_form = pssh(7);
    other_form[32] = 0x1a;
    assert_eq!(pssh_key_id(&other_form), None);
    let key = |pssh| LicenseKey { uri: String::new(), pssh };
    let got = |n: u8, st| (vec![n; 16], st);
    let two = [key(pssh(3)), key(pssh(7))];
    assert!(all_usable(&two, &[got(3, 0), got(7, 0)]));
    // 2 usable keys, but not the one of the audio.
    assert!(!all_usable(&two, &[got(3, 0), got(9, 0), got(7, 2)]));
    // A key without a known id: the number of usable keys decides.
    for form in [Vec::new(), other_form] {
        let unknown = [key(pssh(3)), key(form)];
        assert!(all_usable(&unknown, &[got(3, 0), got(9, 0)]));
        assert!(!all_usable(&unknown, &[got(3, 0)]));
        assert!(!all_usable(&unknown, &[got(3, 0), got(9, 2)]));
    }
}

/// REQ-ATV-023 (5), 027 (2): HTTP 200 with `status` -1002 for the audio key.
#[test]
fn refused_license() {
    let (s, mut l, mut c, _d) = licensed("refuse", Fake { status: (0, -1002, 0), ..Fake::default() });
    let e = err(l.start(&mut c));
    assert!(e.contains("服務沒有發出播放授權") && e.contains("-1002") && !e.contains("地區") && !e.contains("登入"), "{e}");
    assert_eq!(c.calls, ["open 1", "open 2", "open 3", "close 3", "close_all"], "no update");
    assert_eq!(actions(&s), both_starts_and_stop());
    assert_eq!(l.lines, ["[appletv] license requested", "[appletv] fpsRequest start: status=-1002", "[appletv] license released"]);
}

#[test]
fn license_http_error() {
    let (s, mut l, mut c, _d) = licensed("http", Fake { license_http: 503, ..Fake::default() });
    assert!(err(l.start(&mut c)).contains("HTTP 503"));
    // The video `start` failed, so the audio one was not sent. The `stop` has the audio key.
    assert_eq!(actions(&s), [("start".into(), key_uri(3)), ("stop".into(), key_uri(7))]);
    assert!(c.open.is_empty());
    assert_eq!(l.lines[3..], ["[appletv] release: 停止時服務沒有確認釋放播放授權（HTTP 503）", "[appletv] sessions closed n=1"]);
}

/// Both licenses came, but the CDM refused one: the audio license is released.
#[test]
fn cdm_error_releases() {
    let (s, mut l, mut c, _d) = licensed("cdm", Fake::default());
    c.fail_update = true;
    assert_eq!(err(l.start(&mut c)), LICENSE_GENERAL);
    assert_eq!(s.requests("/fps").last().unwrap().key()["lease-action"], "stop");
    assert_eq!(l.lines, ["[appletv] license requested", "[appletv] license released"]);
}

/// A transport error for the user has no address and no query.
#[test]
fn errors_have_no_address() {
    let a = agent(Duration::from_secs(2)).build();
    let e = send(&a, &Url::parse("http://127.0.0.1:9/x?t=SECRETQUERY").unwrap(), &Vec::new(), None).err().unwrap();
    assert!(!format!("{e:#}").contains("SECRETQUERY"));
    assert_eq!(for_user(e, GENERAL).to_string(), GENERAL);
}

/// REQ-ATV-030 (3), (5): the report of the stop, also a refused one, and the release of the license.
#[test]
fn progress_at_the_release() {
    for (status, line) in [(204, "[appletv] progress sent status=204 source=playlist play_head_ms="), (500, "[appletv] progress failed status=500")] {
        let d = login(&format!("progress{status}"), &["pldfltcid"]);
        let s = Fake { now_playing: status, ..Fake::default() }.serve();
        let (mut l, t) = s.open_movie(&d.0).unwrap();
        let c = appletv_login::load(&d.0).unwrap();
        let headers = Client::for_test(&s.base, now).headers(&c.user_token()).unwrap();
        let fields = Fields::new(&json!({"externalId": "x", "channelId": "c", "playablePassThrough": "p"}));
        let params = PARAMS.map(|n| (n, "143470".to_string()));
        let p = Progress::new(Setup::new(&Url::parse(&s.base).unwrap(), ID, fields, &params, &headers, &c, t.timing));
        l.progress = Some(p.clone());
        let mut cdm = FakeCdm::default();
        l.start(&mut cdm).unwrap();
        p.observe(crate::playreport::Snapshot { position_s: Some(3.0), ..Default::default() });
        assert!(l.end(&mut cdm));
        assert_eq!(actions(&s), both_starts_and_stop());
        assert_eq!(l.lines.last().unwrap(), "[appletv] license released");
        assert_eq!((s.requests("play-metadata/vod").len(), s.requests("np/play/json").len()), (1, 1));
        assert!(p.lines.lock().unwrap().iter().any(|x| x.starts_with(line)), "{status}");
        // Once only.
        l.end(&mut cdm);
        assert_eq!(s.requests("np/play/json").len(), 1);
    }
}

/// The observer of an opened movie sends `player-tabs` with the parameters of its page.
#[test]
fn observer_of_a_movie() {
    let d = login("observer", &["pldfltcid"]);
    // The page has the assets, with the text that the request needs.
    let files = Fake::default().serve();
    let more = json!({"canonicalId": ID, "playablePassThrough": "p"});
    let html = page_with(&json!({"playables": [entry(&files.base, more)]}));
    let s = Fake { page: (200, html), ..Fake::default() }.serve();
    let o = s.service().open(&Client::for_test(&s.base, now), &d.0, &movie_ref(), &mut || bail!("no update")).unwrap();
    // No part before the movie in the test playlist.
    assert_eq!(o.content_start_s, Some(0.0));
    (o.observer)(crate::playreport::Snapshot { position_s: Some(0.0), ..Default::default() });
    let until = std::time::Instant::now() + Duration::from_secs(5);
    while s.requests("/player-tabs").is_empty() && std::time::Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
    let q = &s.requests("/player-tabs")[0];
    assert!(q.path().starts_with("/api/uts/v3/contents/umc.cmc.1abc/player-tabs?caller=val-caller&"), "{}", q.path());
    assert!(!q.path().contains("utsk"));
}
