//! Viewing progress tests with a local HTTP server (REQ-ATV-030). All values are made up.
use super::*;
use crate::appletv_auth::testutil::{account_tw, header, Server as Web};
use crate::hls::parse_media;
use std::io::{BufRead, BufReader, Read, Write};

const ID: &str = "umc.cmc.1abc";
const USER_ID: &str = "FAKE-USER-ID";
const PASS: &str = "FAKE-PASS-THROUGH";
const PLAYABLE_PASS: &str = "FAKE-PLAYABLE-PASS";
const PLAYER_TABS: &str = "/api/uts/v3/contents/umc.cmc.1abc/player-tabs";
const METADATA: &str = "/api/uts/v3/contents/play-metadata/vod";
const NOW_PLAYING: &str = "/api/np/play/json";

// ---------------------------------------------------------------- server

#[derive(Clone)]
struct Seen {
    url: Url,
    head: String,
    body: String,
}

impl Seen {
    fn query(&self, name: &str) -> Option<String> {
        self.url.query_pairs().find(|(k, _)| k == name).map(|(_, v)| v.into_owned())
    }
    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap()
    }
}

/// The HTTP statuses of the service. 0: the request gets no answer.
#[derive(Clone, Copy)]
struct Fake {
    metadata: u16,
    now_playing: u16,
}

const OK: Fake = Fake { metadata: 200, now_playing: 204 };

struct Server {
    base: Url,
    seen: Arc<Mutex<Vec<Seen>>>,
}

fn serve(f: Fake) -> Server {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = Url::parse(&format!("http://{}", l.local_addr().unwrap())).unwrap();
    let seen: Arc<Mutex<Vec<Seen>>> = Arc::default();
    let (log, own) = (seen.clone(), base.clone());
    std::thread::spawn(move || {
        let mut open = Vec::new();
        for s in l.incoming() {
            let mut s = s.unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut head = String::new();
            while r.read_line(&mut head).is_ok_and(|n| n > 2) {}
            let mut body = vec![0; header(&head, "content-length").map_or(0, |n| n.parse().unwrap())];
            r.read_exact(&mut body).unwrap();
            let url = own.join(head.split(' ').nth(1).unwrap()).unwrap();
            let (status, answer) = match url.path() {
                METADATA => (f.metadata, json!({"data": {"canonicalId": ID, "nowPlayingPassThrough": PASS, "type": "Movie"}}).to_string()),
                NOW_PLAYING => (f.now_playing, String::new()),
                PLAYER_TABS => (200, "{}".into()),
                _ => (404, String::new()),
            };
            log.lock().unwrap().push(Seen { url, head, body: String::from_utf8(body).unwrap() });
            if status == 0 {
                open.push(s);
                continue;
            }
            let _ = write!(s, "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}", answer.len());
        }
    });
    Server { base, seen }
}

impl Server {
    /// The paths so far, in their order.
    fn paths(&self) -> Vec<String> {
        self.seen.lock().unwrap().iter().map(|q| q.url.path().to_string()).collect()
    }

    fn get(&self, path: &str) -> Seen {
        let all: Vec<Seen> = self.seen.lock().unwrap().iter().filter(|q| q.url.path() == path).cloned().collect();
        assert_eq!(all.len(), 1, "{path}");
        all[0].clone()
    }

    /// `player-tabs` goes out on a thread: wait for it.
    fn wait_start(&self) {
        let until = Instant::now() + Duration::from_secs(5);
        while !self.paths().iter().any(|p| p == PLAYER_TABS) {
            assert!(Instant::now() < until, "no player-tabs request");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

// ---------------------------------------------------------------- the title

/// A media playlist with a part for each number of seconds.
fn playlist(parts: &[f64]) -> MediaPlaylist {
    let parts: Vec<String> = parts.iter().map(|s| format!("#EXTINF:{s},\ns.m4s\n")).collect();
    parse_media(&format!("#EXTM3U\n{}#EXT-X-ENDLIST\n", parts.join("#EXT-X-DISCONTINUITY\n")), "http://x.invalid/a.m3u8").unwrap()
}

const PARTS: [f64; 4] = [8.0, 42.0, 2513.0, 164.0];

fn by_playlist(parts: &[f64]) -> Option<Timing> {
    let p = playlist(parts);
    Timing::new("#EXTM3U\n", &p, [&p].into_iter())
}

fn session_line(name: &str, value: &str) -> String {
    format!("#EXT-X-SESSION-DATA:DATA-ID=\"com.apple.hls.{name}\",VALUE=\"{value}\"\n")
}

/// The numbers of APPLETV-PROGRESS-OBS3: 50 s before, 160 s after, the up-next point at 2600.065 s.
fn session(end: &str) -> String {
    let one = |(n, v): (&str, &str)| session_line(n, v);
    let parts = [
        ("pre-roll.count", "2"),
        ("pre-roll.0.start", "0"),
        ("pre-roll.0.duration", "8.008"),
        ("pre-roll.1.duration", "42.292"),
        ("post-roll.count", "2"),
        ("post-roll.0.duration", "100.1"),
        ("post-roll.1.duration", "60.06"),
        ("feature.duration", "2655.353"),
    ];
    format!("#EXTM3U\n{}{end}", parts.map(one).concat())
}

const OBS3_AUDIO: [f64; 3] = [50.396, 2605.401, 160.480];

fn by_session(end: &str) -> Timing {
    Timing::new(&session(end), &playlist(&[50.3, 2605.353, 160.16]), [&playlist(&OBS3_AUDIO)].into_iter()).unwrap()
}

fn at(position_s: f64) -> Snapshot {
    Snapshot { position_s: Some(position_s), ..Snapshot::default() }
}

fn playable() -> Value {
    json!({"externalId": "EXT-1", "channelId": "tvs.sbd.4000", "playablePassThrough": PLAYABLE_PASS})
}

/// A playback on `s`. `user`: there is a `pldfltcid` cookie.
fn progress(s: &Server, tag: &str, playable: &Value, user: bool, timing: Option<Timing>) -> Arc<Progress> {
    let dir = std::env::temp_dir().join(format!("omniplay-atvprogress-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut c = json!({"media-user-token": "fake-user-token", "itua": "tw"});
    if user {
        c[USER_COOKIE] = json!(USER_ID);
    }
    std::fs::write(dir.join("cookies.json"), c.to_string()).unwrap();
    let c = crate::appletv_login::load(&dir).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let headers = Web::service(|_| account_tw()).client().headers(&c.user_token()).unwrap();
    let params = crate::appletv_web::PARAMS.map(|n| (n, if n == "sf" { "143470".to_string() } else { format!("val-{n}") }));
    Progress::new(Setup::new(&s.base, ID, Fields::new(playable), &params, &headers, &c, timing))
}

fn lines(p: &Progress) -> Vec<String> {
    p.lines.lock().unwrap().clone()
}

/// Play to `position_s`, stop, and give the log lines.
fn play_and_stop(s: &Server, p: &Arc<Progress>, position_s: f64) -> Vec<String> {
    p.observe(at(position_s));
    s.wait_start();
    p.stop().unwrap().wait();
    lines(p)
}

// ---------------------------------------------------------------- positions

/// REQ-ATV-030 (8): the position in the main content.
#[test]
fn main_position() {
    let t = by_playlist(&PARTS).unwrap();
    let main = |s: f64| t.position(at(s)).main;
    assert_eq!([main(59.0), main(30.0), main(50.4), main(5000.0)], [9000, 0, 0, 2_513_000]);
    // OBS2: 58.6 s with 50.008 s before the main content.
    let p = by_playlist(&[8.008, 42.0, 2513.302, 164.164]).unwrap().position(at(58.6));
    assert_eq!((p.player, p.main, p.lead), (59_000, 9000, 50_008));
    // No discontinuity: all of it is the main content.
    let p = by_playlist(&[100.0]).unwrap().position(at(59.0));
    assert_eq!((p.main, p.lead, p.main_length), (59_000, 0, 100_000));
}

/// DEF-ATV-RESUME-LEAD: a play that starts at the bookmark and stops at once does not go back.
#[test]
fn content_start() {
    let session = Timing { content: Content::Session { starts: 50.0, ends: 2600.0, length: 2550.0, total: 2760.0 }, durations: vec![2_760_000] };
    assert_eq!(session.content_start_s(), 50.0);
    assert_eq!(by_playlist(&[8.008, 42.0, 2513.302, 164.164]).unwrap().content_start_s(), 50.008);
    let t = by_playlist(&[8.008, 2513.302]).unwrap();
    assert_eq!(t.content_start_s(), 8.008);
    assert_eq!([t.position(at(334.0)).main, t.position(at(326.0 + t.content_start_s())).main], [326_000; 2]);
    assert_eq!(session.position(at(326.0 + session.content_start_s())).main, 326_000);
}

#[test]
fn two_longest_parts() {
    assert_eq!(by_playlist(&[8.0, 42.0, 42.0]), None);
    assert!(by_playlist(&[8.0, 8.0, 42.0]).is_some());
}

/// REQ-ATV-030 (12), (13): the lengths without session data. The end does not count as watched.
#[test]
fn playlist_lengths() {
    let t = by_playlist(&OBS3_AUDIO).unwrap();
    let p = t.position(at(28.0));
    assert_eq!((p.hls_s, p.media, p.main_length, p.source), (2816, 2_816_277, 2_816_277 - 210_000, "playlist"));
    assert!(!t.position(at(2816.0)).done);
    // The audio track that plays, and the video without one.
    let two = Timing::new("#EXTM3U\n", &playlist(&[10.0]), [&playlist(&[10.5]), &playlist(&[11.4])].into_iter()).unwrap();
    let p = two.position(Snapshot { audio_track: 1, ..at(1.0) });
    assert_eq!((p.media, p.hls_s), (11_400, 11));
    assert_eq!(Timing::new("#EXTM3U\n", &playlist(&[10.0]), [].into_iter()).unwrap().position(at(1.0)).media, 10_000);
}

/// REQ-ATV-030 (14), (15): the session data gives the numbers that the web client sent (OBS3).
#[test]
fn session_numbers() {
    let t = by_session(&session_line("up-next.start", "2600.065"));
    let p = t.position(at(27.809));
    let want = Position { source: "session", player: 28_000, media: 2_760_065, hls_s: 2816, lead: 50_000, main: 0, main_length: 2_550_065, done: false };
    assert_eq!(p, want);
    let p = t.position(at(59.0));
    assert_eq!((p.main, p.done), (9000, false));
    assert!(!t.position(at(2600.0)).done);
    // The script gives the end of the main content as the position after it.
    let p = t.position(at(2601.0));
    assert_eq!((p.main, p.done), (2_600_065, true));
}

/// The end is the first of the 3 names that is there.
#[test]
fn session_end() {
    let end = |more: &str| match by_session(more).content {
        Content::Session { ends, .. } => ends,
        c => panic!("{c:?}"),
    };
    assert_eq!(end(""), 2655.353);
    assert_eq!(end(&session_line("watched.time", "2590")), 2590.0);
    assert_eq!(end(&(session_line("watched.time", "2590") + &session_line("up-next.start", "2580"))), 2580.0);
    // More than what plays: the length of what plays, as the script has it.
    let p = by_session(&session_line("up-next.start", "2700")).position(at(2816.0));
    assert_eq!((p.media, p.main_length, p.main, p.done), (2_816_000, 2_816_000, 2_816_000, true));
}

/// Session data that says no end, or a value that is no number: the playlist decides.
#[test]
fn session_not_usable() {
    let video = playlist(&PARTS);
    let source = |master: &str| Timing::new(master, &video, [&video].into_iter()).unwrap().position(at(59.0)).source;
    assert_eq!(source(&session_line("pre-roll.count", "0")), "playlist");
    assert_eq!(source(&session("").replace("42.292", "x")), "playlist");
    assert_eq!(source(&session("").replace("2655.353", "NaN")), "playlist");
    assert_eq!(source(&session("")), "session");
}

#[test]
fn session_lines() {
    let text = "#EXTM3U\n#EXT-X-SESSION-DATA:DATA-ID=\"com.apple.hls.a\",LANGUAGE=\"en\",VALUE=\"1\"\r\n\
                #EXT-X-SESSION-DATA:DATA-ID=\"COM.APPLE.HLS.b\",VALUE=\"2\",LANGUAGE=\"en\"\n\
                #EXT-X-SESSION-DATA:DATA-ID=\"other\",VALUE=\"3\"\n#EXT-X-SESSION-DATA:DATA-ID=\"c\",URI=\"x\"\n\
                #EXT-X-SESSION-DATA:DATA-ID=\"片\",VALUE=\"4\"\n";
    assert_eq!(session_data(text), HashMap::from([("a", "1"), ("b", "2"), ("other", "3"), ("片", "4")]));
}

// ---------------------------------------------------------------- requests

/// REQ-ATV-030 (1)-(4), (10): the requests, their order, fields and headers, and the log.
#[test]
fn requests_of_a_playback() {
    let s = serve(OK);
    let p = progress(&s, "all", &playable(), true, by_playlist(&PARTS));
    p.observe(Snapshot::default());
    assert!(s.paths().is_empty(), "no frame yet");
    p.observe(at(0.0));
    s.wait_start();
    // Play on, pause, play, seek.
    for x in [at(20.0), Snapshot { paused: true, ..at(20.0) }, at(20.0), Snapshot { seeks: 1, ..at(59.0) }] {
        p.observe(x);
    }
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(s.paths(), [PLAYER_TABS]);
    p.stop().unwrap().wait();
    assert!(p.stop().is_none(), "once only");
    p.observe(at(60.0));
    assert_eq!(s.paths(), [PLAYER_TABS, METADATA, NOW_PLAYING]);

    let names = |q: &Seen| {
        let mut n: Vec<String> = q.url.query_pairs().map(|(k, _)| k.into_owned()).collect();
        n.sort();
        n
    };
    let (tabs, metadata, post) = (s.get(PLAYER_TABS), s.get(METADATA), s.get(NOW_PLAYING));
    assert_eq!(names(&tabs), ["caller", "locale", "pfm", "playablePassThrough", "sf", "utscf", "v"]);
    assert_eq!(names(&metadata), ["brandId", "caller", "externalId", "hlsAssetDuration", "locale", "pfm", "playablePassThrough", "sf", "utscf", "v"]);
    for (n, v) in [("brandId", "tvs.sbd.4000"), ("externalId", "EXT-1"), ("hlsAssetDuration", "2727"), ("playablePassThrough", PLAYABLE_PASS), ("caller", "val-caller")] {
        assert_eq!(metadata.query(n).as_deref(), Some(v), "{n}");
    }
    assert!(post.head.starts_with("POST ") && post.url.query().is_none());
    assert_eq!(
        post.json(),
        json!({
            "context": {
                "user": {"id": USER_ID, "keyspace": "cid"}, "userAgent": web_ua::user_agent(), "appleStoreFront": 143470,
                "source": "Client_Device", "cadence": "Contract", "bundleId": "com.apple.tv", "millisecondsSinceEvent": 0,
            },
            "event": {"vodEvent": {
                "playHeadInMilliseconds": 59000, "mediaLengthInMilliseconds": 2_727_000,
                "mainContentInfo": {"isDone": "Not_Done", "playHeadInMilliseconds": 9000, "lengthInMilliseconds": 2_513_000, "passThrough": PASS},
            }},
        })
    );
    for q in [&tabs, &metadata, &post] {
        assert!(header(&q.head, "authorization").is_some() && header(&q.head, "media-user-token").is_some());
        assert!(header(&q.head, "x-apple-music-user-token").is_none());
        assert_eq!(header(&q.head, "user-agent"), Some(web_ua::user_agent()));
    }
    assert!(header(&post.head, "cookie").is_none());
    assert_eq!(header(&post.head, "content-type"), Some("application/json"));
    assert_eq!(header(&post.head, "sec-ch-ua"), Some(web_ua::sec_ch_ua()));
    let log = lines(&p);
    assert_eq!(log, ["[appletv] progress sent status=204 source=playlist play_head_ms=9000 lead_ms=50000 media_ms=2727000 main_ms=2513000 hls_s=2727"]);
}

/// REQ-ATV-030 (15): after the main content, `isDone` is `Done`.
#[test]
fn watched_to_the_end() {
    let s = serve(OK);
    let p = progress(&s, "done", &playable(), true, Some(by_session(&session_line("up-next.start", "2600.065"))));
    let log = play_and_stop(&s, &p, 2700.0);
    assert_eq!(s.get(NOW_PLAYING).json()["event"]["vodEvent"]["mainContentInfo"]["isDone"], "Done");
    assert_eq!(s.get(METADATA).query("hlsAssetDuration").as_deref(), Some("2816"));
    assert_eq!(log, ["[appletv] progress sent status=204 source=session play_head_ms=2600065 lead_ms=50000 media_ms=2760065 main_ms=2550065 hls_s=2816"]);
}

/// REQ-ATV-030 (5), (6), (10): a refused request. The log has the status and no value.
#[test]
fn refused() {
    for (f, status, sent) in [(Fake { now_playing: 500, ..OK }, 500, true), (Fake { metadata: 403, ..OK }, 403, false)] {
        let s = serve(f);
        let p = progress(&s, &format!("refused{status}"), &playable(), true, by_playlist(&PARTS));
        let log = play_and_stop(&s, &p, 59.0);
        assert_eq!(log, [format!("[appletv] progress failed status={status}")]);
        assert_eq!(s.paths().contains(&NOW_PLAYING.to_string()), sent);
        for secret in [USER_ID, PASS, PLAYABLE_PASS] {
            assert!(!log.concat().contains(secret));
        }
    }
}

/// REQ-ATV-030 (7): the 2 requests end within 5 s when `f` gives no answer to one of them.
fn no_answer_of(f: Fake, tag: &str, paths: &[&str]) {
    let s = serve(f);
    let p = progress(&s, tag, &playable(), true, by_playlist(&PARTS));
    p.observe(at(59.0));
    s.wait_start();
    let t = Instant::now();
    let report = p.stop().unwrap();
    assert!(t.elapsed() < Duration::from_secs(1), "the stop itself does not wait: {:?}", t.elapsed());
    report.wait();
    assert!(t.elapsed() < STOP_LIMIT + Duration::from_secs(1), "{:?}", t.elapsed());
    assert_eq!(lines(&p), ["[appletv] progress failed status=timeout"]);
    assert_eq!(s.paths(), paths);
}

#[test]
fn no_answer() {
    no_answer_of(Fake { now_playing: 0, ..OK }, "timeout", &[PLAYER_TABS, METADATA, NOW_PLAYING]);
}

/// Without the pass-through text there is no `np/play/json`.
#[test]
fn no_answer_metadata() {
    no_answer_of(Fake { metadata: 0, ..OK }, "timeout-metadata", &[PLAYER_TABS, METADATA]);
}

/// REQ-ATV-030 (9), (11), (16): nothing is made up: no request of the stop goes out.
#[test]
fn not_reported() {
    let without = |name: &str| {
        let mut v = playable();
        v.as_object_mut().unwrap().remove(name);
        v
    };
    let cases = [
        ("nouser", playable(), false, by_playlist(&PARTS)),
        ("nomain", playable(), true, None),
        ("nofield names=externalId", without("externalId"), true, by_playlist(&PARTS)),
        ("nofield names=brandId", without("channelId"), true, by_playlist(&PARTS)),
    ];
    for (status, playable, user, timing) in cases {
        let s = serve(OK);
        let p = progress(&s, &status.replace([' ', '='], "-"), &playable, user, timing);
        assert_eq!(play_and_stop(&s, &p, 59.0), [format!("[appletv] progress failed status={status}")]);
        assert_eq!(s.paths(), [PLAYER_TABS]);
    }
    // The web client asks for no tabs without the pass-through text either.
    let s = serve(OK);
    let p = progress(&s, "nopass", &without("playablePassThrough"), true, by_playlist(&PARTS));
    p.observe(at(59.0));
    p.stop().unwrap().wait();
    let until = Instant::now() + Duration::from_secs(5);
    while lines(&p).len() < 2 && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
    let mut log = lines(&p);
    log.sort();
    let line = "[appletv] progress failed status=nofield names=playablePassThrough";
    assert_eq!(log, [line.to_string(), format!("{line} request=player-tabs")]);
    assert!(s.paths().is_empty());
}

/// No frame was shown: nothing was watched.
#[test]
fn no_frame_no_report() {
    let s = serve(OK);
    let p = progress(&s, "noframe", &playable(), true, by_playlist(&PARTS));
    p.observe(Snapshot::default());
    assert!(p.stop().is_none());
    assert!(s.paths().is_empty() && lines(&p).is_empty());
}
