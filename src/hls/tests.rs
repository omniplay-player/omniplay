//! HLS playlist tests on `tests/fixtures/hls/` (REQ-DSN-020..022, 025). The Angel One and
//! Axinom files are the real playlists; the others are made up.
use super::*;

macro_rules! fixture {
    ($f:literal) => {
        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/hls/", $f))
    };
}

const ANGEL: &str = "https://storage.googleapis.com/shaka-demo-assets/angel-one-widevine-hls/hls.m3u8";
const ANGEL_DIR: &str = "https://storage.googleapis.com/shaka-demo-assets/angel-one-widevine-hls/";
const AXINOM: &str = "https://media.axprod.net/TestVectors/MultiKey/Cmaf_h264_1080p_cbcs/manifest.m3u8";
const ANGEL_PSSH: &str = "AAAAPnBzc2gAAAAA7e+LqXnWSs6jyCfc1R0h7QAAAB4iFnNoYWthX2NlYzJmNjRhYTc4OTBhMTFI49yVmwY=";
const B: &str = "https://example.invalid/t/master.m3u8";

fn media(text: &str) -> MediaPlaylist {
    parse_media(text, "https://example.invalid/t/v.m3u8").unwrap()
}

#[test]
fn attributes_with_quoted_commas() {
    let a = attrs(r#"BANDWIDTH=1,CODECS="avc1.4d401f,mp4a.40.2",RESOLUTION=640x480, NAME="a, b""#);
    assert_eq!(attr(&a, "BANDWIDTH"), Some("1"));
    assert_eq!(attr(&a, "CODECS"), Some("avc1.4d401f,mp4a.40.2"));
    assert_eq!(attr(&a, "RESOLUTION"), Some("640x480"));
    assert_eq!(attr(&a, "NAME"), Some("a, b"));
}

#[test]
fn resolve_urls() {
    assert_eq!(resolve("https://h.invalid/a/b/m.m3u8?x=1", "v.m3u8"), "https://h.invalid/a/b/v.m3u8");
    assert_eq!(resolve("https://h.invalid/a/b/m.m3u8", "/c/v.m3u8"), "https://h.invalid/c/v.m3u8");
    assert_eq!(resolve("https://h.invalid/a/m.m3u8", "https://o.invalid/v.m3u8"), "https://o.invalid/v.m3u8");
    assert_eq!(resolve("https://h.invalid/a/m.m3u8", "data:text/plain;base64,AA=="), "data:text/plain;base64,AA==");
}

#[test]
fn not_a_playlist() {
    assert!(parse_master("<MPD/>", B).is_err());
    assert!(parse_media("#EXTM3U\n#EXT-X-ENDLIST\n", B).is_err()); // no segments
    assert!(parse_media("#EXTM3U\nseg.mp4\n", B).is_err()); // no EXTINF
}

/// REQ-DSN-020: variants, audio and subtitle renditions as in the Angel One file.
#[test]
fn angel_master() {
    let m = parse_master(fixture!("angel-master.m3u8"), ANGEL).unwrap();
    assert_eq!(m.variants.len(), 5);
    let v = &m.variants[1];
    assert_eq!(v.uri, format!("{ANGEL_DIR}playlist_v-0576p-1400k-libx264.mp4.m3u8"));
    assert_eq!((v.bandwidth, v.resolution), (8065760, Some((768, 576))));
    assert_eq!(v.codecs, ["avc1.4d401f", "mp4a.40.2"]);
    assert_eq!((v.audio.as_deref(), v.subtitles.as_deref()), (Some("default-audio-group"), Some("default-text-group")));
    let audio: Vec<&Rendition> = m.media.iter().filter(|r| r.kind == MediaType::Audio).collect();
    let subs: Vec<&Rendition> = m.media.iter().filter(|r| r.kind == MediaType::Subtitles).collect();
    assert_eq!((audio.len(), subs.len()), (6, 4));
    assert_eq!(audio[0].lang.as_deref(), Some("en"));
    assert_eq!((audio[0].channels, audio[0].default), (Some(6), true));
    assert_eq!(audio[0].uri.as_deref(), Some(&*format!("{ANGEL_DIR}playlist_a-eng-0384k-aac-6c.mp4.m3u8")));
    let langs: Vec<_> = subs.iter().map(|r| r.lang.as_deref().unwrap()).collect();
    assert_eq!(langs, ["en", "el", "fr", "pt-BR"]);
    assert!(m.session_keys.is_empty());
}

/// REQ-DSN-020: segments, times, EXT-X-MAP, EXT-X-KEY and the discontinuity of Angel One.
#[test]
fn angel_media() {
    let p = parse_media(fixture!("angel-video.m3u8"), &format!("{ANGEL_DIR}playlist_v-0576p-1400k-libx264.mp4.m3u8")).unwrap();
    assert_eq!(p.segments.len(), 15);
    assert!((p.duration() - 60.0).abs() < 1e-9);
    assert!(p.ended);
    assert_eq!(p.maps, vec![ByteRef { uri: format!("{ANGEL_DIR}v-0576p-1400k-libx264-init.mp4"), range: None }]);
    assert_eq!(p.segments[2].uri, format!("{ANGEL_DIR}v-0576p-1400k-libx264-s3.mp4"));
    // Clear lead: segments 1 and 2 have no key, segment 3 starts after the discontinuity.
    assert_eq!(p.segments.iter().map(|s| s.keys).collect::<Vec<_>>()[..4], [0, 0, 1, 1]);
    assert_eq!(p.segments.iter().filter(|s| s.discontinuity).count(), 1);
    assert!(p.segments[2].discontinuity);
    assert_eq!(p.key_sets[1].len(), 1);
    assert_eq!(p.key_sets[1][0].pssh().unwrap(), B64.decode(ANGEL_PSSH).unwrap());
    // REQ-DSN-023: the start times go up across the discontinuity; they never go back to 0.
    for w in p.segments.windows(2) {
        assert!((w[1].start - (w[0].start + w[0].duration)).abs() < 1e-9);
        assert!(w[1].start > w[0].start);
    }
    assert_eq!(p.segments[2].start, 8.0);
    // Audio: uneven EXTINF.
    let a = media(fixture!("angel-audio.m3u8"));
    assert_eq!(a.segments.len(), 15);
    assert!((a.duration() - 60.0).abs() < 1e-9, "{}", a.duration());
}

/// REQ-DSN-020: EXT-X-BYTERANGE (with and without an offset) and an EXT-X-MAP byte range.
#[test]
fn axinom_byte_ranges() {
    let base = "https://media.axprod.net/TestVectors/MultiKey/Cmaf_h264_1080p_cbcs/video-H264-1080-3000k.m3u8";
    let p = parse_media(fixture!("axinom-video.m3u8"), base).unwrap();
    assert_eq!(p.segments.len(), 123);
    assert_eq!(p.maps[0].range, Some(ByteRange { offset: 0, len: 1534 }));
    let r: Vec<ByteRange> = p.segments.iter().map(|s| s.range.unwrap()).collect();
    assert_eq!(r[0], ByteRange { offset: 3042, len: 61192 });
    assert_eq!(r[1], ByteRange { offset: 3042 + 61192, len: 1656263 });
    for w in r.windows(2) {
        assert_eq!(w[1].offset, w[0].offset + w[0].len);
    }
    assert!(p.segments.iter().all(|s| s.uri.ends_with("/video-H264-1080-3000k-video-avc1.mp4")));
    assert!((p.duration() - 734.167).abs() < 1e-6, "{}", p.duration());
    // Widevine and FairPlay keys for the same segments: one set of 2.
    assert_eq!(p.key_sets.len(), 2);
    assert_eq!(p.key_sets[1].len(), 2);
    assert_eq!(key_set_protection(&p.key_sets[1]), Protection::Widevine(Scheme::Cbcs));
    // A range without an offset needs an earlier range of the same file.
    assert!(parse_media("#EXTM3U\n#EXTINF:1,\n#EXT-X-BYTERANGE:100\na.mp4\n", B).is_err());
    assert!(parse_media("#EXTM3U\n#EXTINF:1,\n#EXT-X-BYTERANGE:100@0\na.mp4\n#EXTINF:1,\n#EXT-X-BYTERANGE:100\nb.mp4\n", B).is_err());
}

/// REQ-DSN-020: the PSSH of EXT-X-SESSION-KEY is the same bytes as the base64 in the file.
#[test]
fn session_key_pssh() {
    let m = parse_master(fixture!("codecs-master.m3u8"), B).unwrap();
    assert_eq!(m.session_keys.len(), 1);
    assert_eq!(widevine_pssh(&m, &[]), B64.decode(ANGEL_PSSH).unwrap());
    // The same box in a media playlist is taken once.
    let p = media(fixture!("key-cenc.m3u8"));
    assert_eq!(widevine_pssh(&m, &[&p]), B64.decode(ANGEL_PSSH).unwrap());
    // No Widevine key: no PSSH (the FairPlay URI is never used).
    let empty = Master { variants: Vec::new(), media: Vec::new(), session_keys: Vec::new() };
    assert!(widevine_pssh(&empty, &[&media(fixture!("key-fairplay.m3u8"))]).is_empty());
}

/// REQ-DSN-021: the highest avc1 + AAC variant within the limit.
#[test]
fn select_avc1_aac() {
    let m = parse_master(fixture!("codecs-master.m3u8"), B).unwrap();
    let s = select(&m, (1920, 1080)).unwrap();
    assert_eq!(s.video.uri, "https://example.invalid/t/video/avc-1080.m3u8");
    assert_eq!(s.video.codecs, ["avc1.640028", "mp4a.40.2"]);
    let audio: Vec<_> = s.audio.iter().map(|r| r.uri.as_deref().unwrap()).collect();
    assert_eq!(audio, ["https://example.invalid/t/audio/aac-en.m3u8", "https://example.invalid/t/audio/aac-ja.m3u8"]);
    assert_eq!(s.subtitles.len(), 2);
    assert!(s.subtitles[1].forced);
    // A 854x480 limit: the 480p variant.
    let s = select(&m, (854, 480)).unwrap();
    assert_eq!(s.video.uri, "https://example.invalid/t/video/avc-480.m3u8");
    assert_eq!(s.video.resolution, Some((854, 480)));
    // Below every variant: an error.
    assert!(select(&m, (640, 360)).is_err());
}

/// One audio playlist per language, 2 channels first; the default language first.
#[test]
fn select_audio_per_language() {
    let m = parse_master(fixture!("angel-master.m3u8"), ANGEL).unwrap();
    let s = select(&m, (1920, 1080)).unwrap();
    assert_eq!(s.video.resolution, Some((768, 576)));
    let a: Vec<_> = s.audio.iter().map(|r| (r.lang.as_deref().unwrap(), r.channels)).collect();
    assert_eq!(a, [("en", Some(2)), ("fr", Some(2)), ("de", Some(2)), ("it", Some(2)), ("es", Some(2))]);
    assert_eq!(s.subtitles.len(), 4);
    let ax = parse_master(fixture!("axinom-master.m3u8"), AXINOM).unwrap();
    let s = select(&ax, (1920, 1080)).unwrap();
    assert_eq!(s.video.resolution, Some((1920, 1080)));
    assert_eq!(s.audio.len(), 3);
    assert_eq!(s.subtitles.len(), 3);
}

/// REQ-DSN-022: the 6 cases. cenc and cbcs: encrypted path; AES-128, FairPlay only and
/// ClearKey: not supported; only the audio encrypted: the whole title encrypted.
#[test]
fn protection_cases() {
    let none = Master { variants: Vec::new(), media: Vec::new(), session_keys: Vec::new() };
    let t = |p: &[&str]| {
        let ps: Vec<MediaPlaylist> = p.iter().map(|s| media(s)).collect();
        title_protection(&none, &ps.iter().collect::<Vec<_>>())
    };
    assert_eq!(t(&[fixture!("key-cenc.m3u8")]), Protection::Widevine(Scheme::Cenc));
    assert_eq!(t(&[fixture!("key-cbcs.m3u8")]), Protection::Widevine(Scheme::Cbcs));
    assert_eq!(t(&[fixture!("key-aes128.m3u8")]), Protection::Unsupported("AES-128"));
    assert_eq!(t(&[fixture!("key-fairplay.m3u8")]), Protection::Unsupported("FairPlay only"));
    assert_eq!(t(&[fixture!("key-clearkey.m3u8")]), Protection::Unsupported("ClearKey"));
    // Video clear, audio cenc.
    assert_eq!(t(&[fixture!("key-clear.m3u8"), fixture!("key-cenc.m3u8")]), Protection::Widevine(Scheme::Cenc));
    assert_eq!(t(&[fixture!("key-clear.m3u8")]), Protection::Clear);
    // One unsupported track makes the title unsupported.
    assert_eq!(t(&[fixture!("key-cenc.m3u8"), fixture!("key-aes128.m3u8")]), Protection::Unsupported("AES-128"));
}

#[test]
fn protection_details() {
    let k = |m: &str, f: Option<&str>| Key { method: m.into(), uri: None, keyformat: f.map(String::from) };
    // SAMPLE-AES without KEYFORMAT is identity (the key at the URI): ClearKey-like, not supported.
    assert_eq!(key_set_protection(&[k("SAMPLE-AES", None)]), Protection::Unsupported("ClearKey"));
    assert_eq!(key_set_protection(&[k("SAMPLE-AES", Some("urn:uuid:9a04f079-9840-4286-ab92-e65be0885f95"))]), Protection::Unsupported("no Widevine KEYFORMAT"));
    assert_eq!(key_set_protection(&[k("NONE", None)]), Protection::Clear);
    assert_eq!(key_set_protection(&[k("SAMPLE-AES-CTR", Some("URN:UUID:EDEF8BA9-79D6-4ACE-A3C8-27DCD51D21ED"))]), Protection::Widevine(Scheme::Cenc));
    assert_eq!(combine([Protection::Widevine(Scheme::Cenc), Protection::Widevine(Scheme::Cbcs)]), Protection::Unsupported("both cenc and cbcs"));
    // METHOD=NONE ends encryption for the next segments.
    let p = media("#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"k\"\n#EXTINF:1,\na.ts\n#EXT-X-KEY:METHOD=NONE\n#EXTINF:1,\nb.ts\n");
    assert_eq!(p.segments.iter().map(|s| s.keys).collect::<Vec<_>>(), [1, 0]);
}

/// REQ-DSN-022: Angel One is cenc as a title, and its clear lead segments belong to it.
#[test]
fn angel_is_cenc_with_clear_lead() {
    let m = parse_master(fixture!("angel-master.m3u8"), ANGEL).unwrap();
    let v = media(fixture!("angel-video.m3u8"));
    let a = media(fixture!("angel-audio.m3u8"));
    assert_eq!(title_protection(&m, &[&v, &a]), Protection::Widevine(Scheme::Cenc));
    // The first 2 segments have no key, but the title (and so the engine path) is cenc.
    assert_eq!(key_set_protection(&v.key_sets[v.segments[0].keys]), Protection::Clear);
    assert_eq!(key_set_protection(&v.key_sets[v.segments[2].keys]), Protection::Widevine(Scheme::Cenc));
}

#[test]
fn subtitle_playlist() {
    let p = parse_media(fixture!("angel-subs.m3u8"), &format!("{ANGEL_DIR}playlist_s-en.webvtt.m3u8")).unwrap();
    assert_eq!(p.segments.len(), 16);
    assert_eq!(p.segments[0].uri, format!("{ANGEL_DIR}s-en-s1.vtt"));
    assert!(p.maps.is_empty());
}

/// REQ-DSN-025: the 3 Angel One segments merge into one track. The cue that spans the
/// segment boundary is in 2 segments and is taken once.
#[test]
fn angel_subtitle_segments_merge() {
    let segs = [fixture!("angel-s1.vtt"), fixture!("angel-s2.vtt"), fixture!("angel-s3.vtt")];
    let per: Vec<usize> = segs.iter().map(|s| crate::subs::parse(s).unwrap().cues().len()).collect();
    assert_eq!(per, [1, 2, 1]);
    let t = crate::subs::parse(&crate::subs::merge_segments(&segs).unwrap()).unwrap();
    let c = t.cues();
    // 4 cues in the segments, 2 of them repeats of a cue already taken.
    assert_eq!(c.len(), per.iter().sum::<usize>() - 2);
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    assert!(near(c[0].start, 3.837) && near(c[0].end, 7.299), "{:?}", (c[0].start, c[0].end));
    assert!(near(c[1].start, 7.466) && near(c[1].end, 11.845), "{:?}", (c[1].start, c[1].end));
    assert_eq!(c[1].lines.len(), 2);
}

/// REQ-DSN-017 (lead decision 59 addition 4): a made-up master playlist. `a-*-clear` playlists
/// have no key (`key-clear.m3u8`), `a-*-enc` playlists have a Widevine key (`key-cenc.m3u8`).
const AUDIO_MIX: &str = r#"#EXTM3U
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID="aac",LANGUAGE="en",NAME="English",DEFAULT=YES,CHANNELS="2",URI="a-en-clear.m3u8"
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID="aac",LANGUAGE="en",NAME="English",CHANNELS="2",URI="a-en-enc.m3u8"
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID="aac",LANGUAGE="en",NAME="English 5.1",CHANNELS="6",URI="a-en6-clear.m3u8"
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID="aac",LANGUAGE="ja",NAME="Japanese",CHANNELS="2",URI="a-ja-clear.m3u8"
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID="aac",LANGUAGE="ko",NAME="Korean",CHANNELS="2",URI="a-ko-enc.m3u8"
#EXT-X-STREAM-INF:BANDWIDTH=2000000,CODECS="avc1.64001f,mp4a.40.2",RESOLUTION=1280x720,AUDIO="aac"
v.m3u8
"#;

/// Encryption signal of a made-up audio playlist, read from the fixture its name points to.
fn audio_mix_encrypted(asked: &mut Vec<String>) -> impl FnMut(&Rendition) -> bool + '_ {
    move |r| {
        let u = r.uri.clone().unwrap();
        let text = if u.ends_with("-enc.m3u8") { fixture!("key-cenc.m3u8") } else { fixture!("key-clear.m3u8") };
        asked.push(u.rsplit('/').next().unwrap().to_string());
        media(text).key_sets.iter().any(|k| key_set_protection(k) != Protection::Clear)
    }
}

fn audio_mix_choice(default_lang: &str) -> (Vec<(String, String)>, Vec<String>) {
    let text = AUDIO_MIX.replace("DEFAULT=YES,", "").replace(&format!(r#"LANGUAGE="{default_lang}","#), &format!(r#"LANGUAGE="{default_lang}",DEFAULT=YES,"#));
    let m = parse_master(&text, B).unwrap();
    let mut asked = Vec::new();
    let s = select_with(&m, (1920, 1080), &mut audio_mix_encrypted(&mut asked)).unwrap();
    let a = s.audio.iter().map(|r| (r.lang.clone().unwrap(), r.uri.as_deref().unwrap().rsplit('/').next().unwrap().to_string())).collect();
    (a, asked)
}

fn pair(l: &str, f: &str) -> (String, String) {
    (l.to_string(), f.to_string())
}

/// Same language and format, one clear and one encrypted: the encrypted one. The 6-channel
/// track (another format) is not taken, and only the tie is checked for encryption.
#[test]
fn audio_same_language_and_format_takes_the_encrypted_one() {
    let (a, asked) = audio_mix_choice("en");
    assert_eq!(a, [pair("en", "a-en-enc.m3u8"), pair("ja", "a-ja-clear.m3u8"), pair("ko", "a-ko-enc.m3u8")]);
    assert_eq!(asked, ["a-en-clear.m3u8", "a-en-enc.m3u8"]);
}

/// The preferred language has only a clear track: that track, first.
#[test]
fn audio_only_clear_in_the_language() {
    let (a, _) = audio_mix_choice("ja");
    assert_eq!(a[0], pair("ja", "a-ja-clear.m3u8"));
}

/// The preferred language has only an encrypted track: that track, first.
#[test]
fn audio_only_encrypted_in_the_language() {
    let (a, _) = audio_mix_choice("ko");
    assert_eq!(a[0], pair("ko", "a-ko-enc.m3u8"));
}

/// DEF-DSN-MULTIMAP case 1: init segments A, B, A between `EXT-X-DISCONTINUITY` tags: the
/// repeated A keeps its index. The summary has one line per run, without the signed path.
#[test]
fn multimap_same_init_once() {
    let p = media(fixture!("multimap-aba.m3u8"));
    assert_eq!(p.maps.len(), 2);
    assert_eq!(p.maps[0].uri, "https://example.invalid/t/t-BUMPER/init.mp4");
    assert_eq!(p.maps[1].uri, "https://example.invalid/t/t-MAIN/init.mp4");
    assert_eq!(p.segments.iter().map(|s| s.map).collect::<Vec<_>>(), [Some(0), Some(1), Some(1), Some(0)]);
    assert_eq!(p.first_unmapped(), None);
    assert_eq!(
        p.map_summary(),
        [
            "map 1/2: segments 1-1 (4.0s), keys clear, dir ...-BUMPER",
            "map 2/2: segments 2-3 (8.0s), keys clear, dir ...-MAIN",
            "map 1/2: segments 4-4 (2.0s), keys clear",
        ]
    );
    // Same URI with another byte range is another init segment.
    let p = media("#EXTM3U\n#EXT-X-MAP:URI=\"i.mp4\",BYTERANGE=\"10@0\"\n#EXTINF:1,\na.mp4\n#EXT-X-MAP:URI=\"i.mp4\",BYTERANGE=\"10@10\"\n#EXTINF:1,\nb.mp4\n");
    assert_eq!(p.maps.len(), 2);
}

/// DEF-DSN-MULTIMAP case 2: a segment before the first `EXT-X-MAP` (TS).
#[test]
fn multimap_segment_without_map() {
    let p = media(fixture!("multimap-ts.m3u8"));
    assert_eq!(p.first_unmapped(), Some(0));
    assert_eq!(p.map_summary()[0], "map none: segments 1-1 (4.0s), keys clear, dir t");
}

/// DEF-DSN-MULTIMAP case 3: a clear part with its init segment, then a cenc part with
/// another one: per segment the key sets differ; the title is cenc (decision 54).
#[test]
fn multimap_clear_then_cenc() {
    let p = media(fixture!("multimap-clear-cenc.m3u8"));
    assert_eq!(p.maps.len(), 2);
    assert_eq!(p.segments.iter().map(|s| s.map).collect::<Vec<_>>(), [Some(0), Some(0), Some(1), Some(1)]);
    assert_eq!(key_set_protection(&p.key_sets[p.segments[0].keys]), Protection::Clear);
    assert_eq!(key_set_protection(&p.key_sets[p.segments[2].keys]), Protection::Widevine(Scheme::Cenc));
    let none = Master { variants: Vec::new(), media: Vec::new(), session_keys: Vec::new() };
    assert_eq!(title_protection(&none, &[&p]), Protection::Widevine(Scheme::Cenc));
    let s = p.map_summary();
    assert_eq!(s[0], "map 1/2: segments 1-2 (8.0s), keys clear, dir a");
    assert_eq!(s[1], "map 2/2: segments 3-4 (8.0s), keys cenc, dir b");
}

/// A local HTTP server for the tests: `files` by path (query cut), 404 for the rest.
fn serve(files: Vec<(String, String)>) -> String {
    use std::io::{BufRead, BufReader, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for c in l.incoming() {
            let Ok(mut c) = c else { continue };
            let mut r = BufReader::new(c.try_clone().unwrap());
            let mut line = String::new();
            if r.read_line(&mut line).is_err() {
                continue;
            }
            loop {
                let mut h = String::new();
                if r.read_line(&mut h).map_or(true, |n| n == 0) || h == "\r\n" {
                    break;
                }
            }
            let path = line.split(' ').nth(1).unwrap_or("/").split('?').next().unwrap_or("").trim_start_matches('/').to_string();
            let _ = match files.iter().find(|(p, _)| *p == path) {
                Some((_, b)) => c.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len()).as_bytes()),
                None => c.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
            };
        }
    });
    base
}

/// Signature markers of the test URLs: none may be in an error or a log line.
fn assert_no_signature(t: &str) {
    for s in ["hmac=", "psid=", "aid=", "did=", "SIG"] {
        assert!(!t.contains(s), "{s} in {t}");
    }
}

/// PR #211 review 1 (REQ-MSV-061): a segment without EXTINF, with a signature in its path
/// and query, absolute or relative: the error names it by number. The full error of `open`
/// (the chosen audio playlist) and the track choice log line hold no signature.
#[test]
fn segment_uri_not_in_errors() {
    let dir = "p/a=1~hmac=SIGP~psid=2~aid=3~did=4";
    for seg in ["s/a=1~hmac=SIG1~psid=p~aid=a~did=d/seg.m4s?hmac=SIG2&psid=x", "https://cdn.invalid/aid=1~did=2~hmac=SIG3/seg.m4s?psid=SIG4#hmac=SIG5"] {
        let bad = format!("#EXTM3U\n#EXT-X-MAP:URI=\"i.mp4\"\n#EXTINF:4,\nok.m4s\n{seg}\n");
        let master = "#EXTM3U\n#EXT-X-MEDIA:TYPE=AUDIO,URI=\"a1.m3u8?hmac=SIGQ\",GROUP-ID=\"a\",LANGUAGE=\"en\",NAME=\"a1\",CHANNELS=\"2\"\n#EXT-X-MEDIA:TYPE=AUDIO,URI=\"a2.m3u8?psid=SIGR\",GROUP-ID=\"a\",LANGUAGE=\"en\",NAME=\"a2\",CHANNELS=\"2\"\n#EXT-X-STREAM-INF:BANDWIDTH=1,CODECS=\"avc1.4d401f,mp4a.40.2\",RESOLUTION=640x480,AUDIO=\"a\"\nv.m3u8?aid=SIGV\n".to_string();
        let base = serve(vec![
            (format!("{dir}/m.m3u8"), master),
            (format!("{dir}/v.m3u8"), "#EXTM3U\n#EXT-X-MAP:URI=\"i.mp4\"\n#EXTINF:4,\nv1.m4s\n".into()),
            (format!("{dir}/a1.m3u8"), bad.clone()),
            (format!("{dir}/a2.m3u8"), bad.clone()),
        ]);
        let url = format!("{base}{dir}/a1.m3u8?hmac=SIGQ");
        let e = parse_media(&bad, &url).unwrap_err();
        assert_eq!(format!("{e:#}"), "segment 2 without EXTINF");
        // The track choice log line (both candidates fail; the first is chosen).
        let log = audio_skip_log(&url, &e);
        assert!(log.starts_with("[hls] audio playlist ") && log.contains("segment 2 without EXTINF"), "{log}");
        assert_no_signature(&log);
        let e = format!("{:#}", open(&ureq::agent(), &format!("{base}{dir}/m.m3u8?did=SIGM"), (1920, 1080)).unwrap_err());
        assert!(e.contains("segment 2 without EXTINF") && e.contains("/…/a1.m3u8"), "{e}");
        assert_no_signature(&e);
    }
    // A bad EXTINF value: the error has the segment number, not the line.
    let e = parse_media("#EXTM3U\n#EXTINF:x hmac=SIG,\na.m4s\n", "https://h/v.m3u8").unwrap_err();
    assert_eq!(format!("{e:#}"), "segment 1: bad EXTINF duration");
}

/// APPLETV-PLAY: `HDCP-LEVEL`, the Widevine keys once each, and the kept playlist texts.
#[test]
fn hdcp_keys_and_kept_texts() {
    let m = parse_master("#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1,HDCP-LEVEL=TYPE-0\na\n#EXT-X-STREAM-INF:BANDWIDTH=1\nb\n", B).unwrap();
    assert_eq!(m.variants.iter().map(|v| v.hdcp_level.as_deref()).collect::<Vec<_>>(), [Some("TYPE-0"), None]);
    let p = media(fixture!("axinom-video.m3u8"));
    assert_eq!(widevine_keys(&p).len(), 1);
    assert!(widevine_keys(&media(fixture!("key-fairplay.m3u8"))).is_empty());

    let agent = ureq::agent();
    let url = "http://127.0.0.1:9/kept.m3u8";
    let kept = keep_texts(vec![(url.into(), "one".into())]);
    let again = keep_texts(vec![(url.into(), "one".into())]);
    drop(kept);
    assert_eq!(fetch_text(&agent, url).unwrap(), "one");
    assert!(fetch_text(&agent, "http://127.0.0.1:9/other.m3u8").is_err());
    drop(again);
    assert!(fetch_text(&agent, url).is_err());
}
