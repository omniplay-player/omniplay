use super::*;

fn sp(text: &str, italic: bool, bold: bool) -> Span {
    Span { text: text.to_string(), italic, bold }
}

fn plain(text: &str) -> Span {
    sp(text, false, false)
}

fn one(src: &str) -> Cue {
    let t = parse(src).unwrap();
    assert_eq!(t.cues().len(), 1, "expected exactly one cue");
    t.cues()[0].clone()
}

#[test]
fn header_required() {
    assert!(parse("").is_err());
    assert!(parse("00:01.000 --> 00:02.000\nhi\n").is_err());
    assert!(parse("WEBVTTX\n").is_err());
    assert!(parse("WEBVTT\n").unwrap().cues().is_empty());
    assert!(parse("WEBVTT - some title\n").is_ok());
}

#[test]
fn bom() {
    let c = one("\u{feff}WEBVTT\n\n00:01.000 --> 00:02.000\nhi\n");
    assert_eq!(c.lines, vec![vec![plain("hi")]]);
}

#[test]
fn x_timestamp_map_header() {
    let c = one("WEBVTT\nX-TIMESTAMP-MAP=MPEGTS:900000,LOCAL:00:00:00.000\n\n00:01.000 --> 00:02.000\nhi\n");
    assert_eq!((c.start, c.end), (1.0, 2.0));
}

#[test]
fn note_and_style_blocks_skipped() {
    let src = "WEBVTT\n\nSTYLE\n::cue { color: red }\n\nNOTE this is a comment\n\
               with 00:00.000 --> 00:01.000 inside\n\nNOTE\nmultiline\n\n\
               REGION\nid:r1\n\n00:01.000 --> 00:02.000\nhi\n";
    let c = one(src);
    assert_eq!(c.lines, vec![vec![plain("hi")]]);
}

#[test]
fn cue_id_optional() {
    let t = parse("WEBVTT\n\n1\n00:01.000 --> 00:02.000\na\n\n00:03.000 --> 00:04.000\nb\n\nid-x\n00:05.000 --> 00:06.000\nc\n").unwrap();
    let texts: Vec<_> = t.cues().iter().map(|c| c.lines[0][0].text.as_str()).collect();
    assert_eq!(texts, ["a", "b", "c"]);
}

#[test]
fn timestamp_formats() {
    let c = one("WEBVTT\n\n01:47.250 --> 01:02:03.004\nx\n");
    assert_eq!(c.start, 107.25);
    assert_eq!(c.end, 3723.004);
    let c = one("WEBVTT\n\n100:00:00.000 --> 100:00:01.500\nx\n");
    assert_eq!((c.start, c.end), (360000.0, 360001.5));
}

#[test]
fn bad_timestamp_cue_skipped() {
    let t = parse("WEBVTT\n\n00:01 --> 00:02.000\nbad\n\n00:61.000 --> 00:62.000\nbad\n\n00:03.000 --> 00:04.000\ngood\n").unwrap();
    assert_eq!(t.cues().len(), 1);
    assert_eq!(t.cues()[0].lines[0][0].text, "good");
}

#[test]
fn cue_settings() {
    let c = one("WEBVTT\n\n00:01.000 --> 00:02.000 line:10% position:25.5% align:start size:80%\nx\n");
    assert_eq!(c.line, Some(10.0));
    assert_eq!(c.position, Some(25.5));
    assert_eq!(c.align.as_deref(), Some("start"));
    // Netflix style: value with alignment suffix.
    let c = one("WEBVTT\n\n00:01.000 --> 00:02.000 position:50.00%,middle align:middle size:80.00% line:84.67%,end\nx\n");
    assert_eq!(c.line, Some(84.67));
    assert_eq!(c.position, Some(50.0));
    assert_eq!(c.align.as_deref(), Some("middle"));
    // No settings / non-percentage line number.
    let c = one("WEBVTT\n\n00:01.000 --> 00:02.000 line:-1\nx\n");
    assert_eq!((c.line, c.position, c.align), (None, None, None));
}

#[test]
fn multiline_text() {
    let c = one("WEBVTT\n\n00:01.000 --> 00:02.000\nline one\nline two\n");
    assert_eq!(c.lines, vec![vec![plain("line one")], vec![plain("line two")]]);
}

#[test]
fn italic_bold() {
    let c = one("WEBVTT\n\n00:01.000 --> 00:02.000\na <i>b</i> <b>c</b>\n");
    assert_eq!(c.lines[0], vec![plain("a "), sp("b", true, false), plain(" "), sp("c", false, true)]);
}

#[test]
fn nested_italic_bold() {
    let c = one("WEBVTT\n\n00:01.000 --> 00:02.000\n<i>a<b>b<i>c</i>d</b>e</i>f\n");
    assert_eq!(
        c.lines[0],
        vec![sp("a", true, false), sp("bcd", true, true), sp("e", true, false), plain("f")]
    );
}

#[test]
fn style_carries_across_lines() {
    let c = one("WEBVTT\n\n00:01.000 --> 00:02.000\n<i>one\ntwo</i> three\n");
    assert_eq!(c.lines, vec![vec![sp("one", true, false)], vec![sp("two", true, false), plain(" three")]]);
}

#[test]
fn other_tags_stripped() {
    let c = one("WEBVTT\n\n00:01.000 --> 00:02.000\n<v Bob>Hi <c.yellow.bg_black>there</c></v> <u>u</u><00:01.500>x <i.foo>it</i>\n");
    assert_eq!(c.lines[0], vec![plain("Hi there ux "), sp("it", true, false)]);
}

#[test]
fn unclosed_tag_kept_as_text() {
    let c = one("WEBVTT\n\n00:01.000 --> 00:02.000\na < b\n");
    assert_eq!(c.lines[0], vec![plain("a < b")]);
}

#[test]
fn entities() {
    let c = one("WEBVTT\n\n00:01.000 --> 00:02.000\n&amp; &lt;i&gt; &lrm;x&rlm;&nbsp;y &#65;&#x42; &bogus; a&b\n");
    assert_eq!(c.lines[0], vec![plain("& <i> \u{200e}x\u{200f}\u{a0}y AB &bogus; a&b")]);
}

#[test]
fn crlf_and_cr() {
    let c = one("WEBVTT\r\n\r\n1\r\n00:01.000 --> 00:02.000 line:90%\r\n<i>a</i>\r\nb\r\n");
    assert_eq!(c.line, Some(90.0));
    assert_eq!(c.lines, vec![vec![sp("a", true, false)], vec![plain("b")]]);
    let c = one("WEBVTT\r\r00:01.000 --> 00:02.000\rx\r");
    assert_eq!(c.lines, vec![vec![plain("x")]]);
}

#[test]
fn multiple_blank_lines_between_blocks() {
    let t = parse("WEBVTT\n\n\n\n00:01.000 --> 00:02.000\na\n\n\n00:03.000 --> 00:04.000\nb").unwrap();
    assert_eq!(t.cues().len(), 2);
}

fn track() -> Track {
    // Out of order on purpose; c overlaps a and b.
    parse(
        "WEBVTT\n\n00:05.000 --> 00:07.000\nb\n\n00:01.000 --> 00:03.000\na\n\n\
         00:02.000 --> 00:06.000\nc\n\n00:10.000 --> 00:11.000\nd\n",
    )
    .unwrap()
}

fn texts(cues: Vec<&Cue>) -> Vec<&str> {
    cues.iter().map(|c| c.lines[0][0].text.as_str()).collect()
}

#[test]
fn sorted_by_start() {
    let t = track();
    let starts: Vec<f64> = t.cues().iter().map(|c| c.start).collect();
    assert_eq!(starts, [1.0, 2.0, 5.0, 10.0]);
}

#[test]
fn at_before() {
    assert!(track().at(0.0).is_empty());
    assert!(track().at(0.999).is_empty());
}

#[test]
fn at_inside() {
    assert_eq!(texts(track().at(1.5)), ["a"]);
    assert_eq!(texts(track().at(10.5)), ["d"]);
}

#[test]
fn at_boundaries() {
    let t = track();
    assert_eq!(texts(t.at(1.0)), ["a"]); // start inclusive
    assert_eq!(texts(t.at(3.0)), ["c"]); // a's end exclusive
    assert_eq!(texts(t.at(7.0)), Vec::<&str>::new()); // b's end exclusive
    assert_eq!(texts(t.at(10.0)), ["d"]);
    assert!(t.at(11.0).is_empty());
}

#[test]
fn at_overlap() {
    let t = track();
    assert_eq!(texts(t.at(2.5)), ["a", "c"]);
    assert_eq!(texts(t.at(5.5)), ["c", "b"]);
}

#[test]
fn at_gap_and_after() {
    let t = track();
    assert!(t.at(8.0).is_empty());
    assert!(t.at(12.0).is_empty());
    assert!(t.at(1e9).is_empty());
}

#[test]
fn at_long_cue_spanning_many() {
    // A long cue must be found even when many short cues start after it.
    let mut src = String::from("WEBVTT\n\n00:00.000 --> 01:00.000\nlong\n");
    for i in 1..50 {
        src += &format!("\n00:{i:02}.000 --> 00:{i:02}.500\ns{i}\n");
    }
    let t = parse(&src).unwrap();
    assert_eq!(texts(t.at(30.2)), ["long", "s30"]);
    assert_eq!(texts(t.at(55.0)), ["long"]);
}

#[test]
fn empty_track_at() {
    assert!(parse("WEBVTT\n").unwrap().at(1.0).is_empty());
}

#[test]
fn ruby_annotation_dropped() {
    let c = one("WEBVTT\n\n00:01.000 --> 00:02.000\n<ruby>漢<rt>ㄏㄢˋ</rt>字<rt>ㄗˋ</rt></ruby>的<i>注<ruby>音<rt>ㄧㄣ</rt></ruby></i>\n");
    assert_eq!(c.lines, vec![vec![plain("漢字的"), sp("注音", true, false)]]);
}

#[test]
fn ruby_unclosed_rt_ends_at_ruby_close() {
    let c = one("WEBVTT\n\n00:01.000 --> 00:02.000\n<ruby>字<rt>ㄗˋ</ruby>後\n");
    assert_eq!(c.lines, vec![vec![plain("字後")]]);
}

// ---- HLS WebVTT segments (D1-HLS, REQ-DSN-025) ----

fn hls_fixture(name: &str) -> String {
    std::fs::read_to_string(format!("{}/tests/fixtures/hls/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

#[test]
fn merge_segments_timestamp_map() {
    // s1: MPEGTS 900000 (10 s), LOCAL 0 -> +10 s. s2: MPEGTS 1260000 (14 s), LOCAL 4 s -> +10 s.
    let segs = [hls_fixture("map-s1.vtt"), hls_fixture("map-s2.vtt")];
    let t = parse(&merge_segments(&segs).unwrap()).unwrap();
    let times: Vec<(f64, f64)> = t.cues().iter().map(|c| (c.start, c.end)).collect();
    assert_eq!(times, [(11.0, 12.5), (13.5, 14.2), (14.0, 15.0)]);
    // Settings and markup are kept; the NOTE block is dropped, the cue id kept.
    assert_eq!(t.cues()[0].line, Some(90.0));
    assert_eq!(t.cues()[0].lines, vec![vec![Span { text: "first".into(), italic: true, bold: false }]]);
    assert_eq!(t.cues()[2].lines, vec![vec![plain("third")]]);
}

#[test]
fn merge_segments_order_and_empty() {
    let s1 = "WEBVTT\n\n00:00:01.000 --> 00:00:02.000\na\n";
    let s2 = "\u{feff}WEBVTT\r\n\r\n00:00:05.000 --> 00:00:06.000\r\nb\r\n";
    // Empty segments (no bytes, or only the header) add no cues.
    let segs = ["", s1, "WEBVTT\n\n", s2, "WEBVTT\nX-TIMESTAMP-MAP=MPEGTS:0,LOCAL:00:00:00.000\n"];
    let merged = merge_segments(&segs).unwrap();
    let texts: Vec<String> = parse(&merged).unwrap().cues().iter().map(|c| c.lines[0][0].text.clone()).collect();
    assert_eq!(texts, ["a", "b"]);
    // Playlist order: a cue repeated in the next segment is taken once.
    let rep = parse(&merge_segments(&[s1, s1, s2]).unwrap()).unwrap();
    assert_eq!(rep.cues().len(), 2);
    // No segment at all: a valid empty track.
    assert!(parse(&merge_segments::<&str>(&[]).unwrap()).unwrap().cues().is_empty());
    // A segment that is not WebVTT, or a bad map, is an error for the whole track.
    assert!(merge_segments(&[s1, "<tt/>"]).is_err());
    assert!(merge_segments(&["WEBVTT\nX-TIMESTAMP-MAP=MPEGTS:x,LOCAL:00:00:00.000\n"]).is_err());
}

// ---- timing log (Q-VTT-TSMAP, TD-VTT-TSMAP-LOG) ----

fn log_lines(src: &str) -> Vec<String> {
    timing_lines(src, &parse(src).unwrap())
}

#[test]
fn timing_lines_with_header() {
    // BOM and CRLF; 4 cues out of order: the first 3 by start time, no text.
    let src = "\u{feff}WEBVTT\r\nX-TIMESTAMP-MAP=LOCAL:00:00:01.500,MPEGTS:900000\r\n\r\n\
               00:05.000 --> 00:06.000\r\nc\r\n\r\n00:01.001 --> 00:02.000\r\na\r\n\r\n\
               00:03.000 --> 00:04.000\r\nb\r\n\r\n00:07.000 --> 00:08.000\r\nd\r\n";
    assert_eq!(
        log_lines(src),
        [
            "[subs] tsmap mpegts=900000 local_ms=1500 applied=no",
            "[subs] cue n=1 start_ms=1001",
            "[subs] cue n=2 start_ms=3000",
            "[subs] cue n=3 start_ms=5000",
        ]
    );
    // `applied=no`: the header does not move the times.
    assert_eq!(parse(src).unwrap().cues()[0].start, 1.001);
}

#[test]
fn timing_lines_without_header() {
    assert_eq!(log_lines("WEBVTT\n\n00:01.000 --> 00:02.000\nhi\n"), ["[subs] tsmap none", "[subs] cue n=1 start_ms=1000"]);
    assert_eq!(log_lines("WEBVTT\n"), ["[subs] tsmap none"]);
}

#[test]
fn timing_lines_bad_header() {
    for map in ["MPEGTS:x,LOCAL:00:00:00.000", "MPEGTS:900000", ""] {
        let src = format!("WEBVTT\nX-TIMESTAMP-MAP={map}\n\n00:01.000 --> 00:02.000\nhi\n");
        assert_eq!(log_lines(&src), ["[subs] tsmap bad", "[subs] cue n=1 start_ms=1000"], "{map:?}");
    }
}
