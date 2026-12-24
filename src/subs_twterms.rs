//! Traditional Chinese subtitles: Mainland terms to Taiwan terms (TD-SUB-TWTERMS, lead
//! decisions 101 and 102, REQ-PLAY-057 to 059).
//!
//! Dictionary: OpenCC 1.4.2 `t2twp` as opencc-js 1.4.2 builds it (`from: 't', to: 'twp'`), two
//! stages, each a longest match from left to right:
//! 1. `TWPhrases.txt` (Taiwan phrases).
//! 2. `TWVariantsPhrases.txt`, then `TWVariants.txt` (Taiwan variant characters; on the same key
//!    the phrase file wins).
//!
//! The files are in `src/opencc/` (Apache-2.0, see the README there) and in the program
//! (`include_str!`): nothing is downloaded, no request is sent.
//!
//! `subs_twterms.tsv` adds the supplement table (`add`) and the exception table (`keep`) to
//! stage 1, with priority over OpenCC on the same key. A match from these tables is final:
//! stage 2 does not change it. An exception word works only when it is itself the longest match;
//! a longer OpenCC phrase that contains it still converts.
//!
//! Only the text of each span changes; tags, times, positions and styles stay. A track is
//! converted once after the parse (`apply`); both texts are kept (`subs::Track::set_alt`) so the
//! panel switch (`set_enabled`) needs no new download.
//!
//! The log has the language and the changed character count, never the subtitle text. With the
//! word pair log option (`--sub-twterms-log` or `OMNIPLAY_SUB_TWTERMS_LOG=1`, REQ-PLAY-064, lead
//! decision 118) it also lists each changed word and its count, never a whole sentence. The
//! pairs are counted in the conversion loop, only when the option is on.

use crate::subs::{Cue, Track};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

const TW_PHRASES: &str = include_str!("opencc/TWPhrases.txt");
const TW_VARIANTS_PHRASES: &str = include_str!("opencc/TWVariantsPhrases.txt");
const TW_VARIANTS: &str = include_str!("opencc/TWVariants.txt");
/// Supplement and exception tables (REQ-PLAY-058).
const TABLES: &str = include_str!("subs_twterms.tsv");

/// Command line option (REQ-PLAY-059).
pub const ARG: &str = "--sub-twterms";
/// `userenv` name: `OMNIPLAY_SUB_TWTERMS`.
pub const ENV: &str = "SUB_TWTERMS";
/// `settings.json` field.
const SETTING: &str = "sub_twterms";
/// Command line option of the word pair log (REQ-PLAY-064), no value.
pub const LOG_ARG: &str = "--sub-twterms-log";
/// `userenv` name: `OMNIPLAY_SUB_TWTERMS_LOG`.
pub const LOG_ENV: &str = "SUB_TWTERMS_LOG";
/// Most word pair lines in the log for one track (REQ-PLAY-064).
const MAX_PAIR_LINES: usize = 100;

/// Changed words and their counts: (original, replacement) -> count.
pub type Pairs = HashMap<(String, String), usize>;

/// Add one changed word to `pairs`, if counting.
fn count(pairs: &mut Option<&mut Pairs>, from: &str, to: &str) {
    if let Some(p) = pairs {
        *p.entry((from.to_string(), to.to_string())).or_default() += 1;
    }
}

/// The log lines for `pairs` (REQ-PLAY-064): `subs twterms pair <original> -> <new> x<count>`,
/// highest count first, then original in Unicode order. At most 100 lines; when there are more
/// pairs, one more line `subs twterms pair ... <rest> more`. No pairs: no lines.
pub fn pair_lines(pairs: &Pairs) -> Vec<String> {
    let mut v: Vec<(&(String, String), &usize)> = pairs.iter().collect();
    v.sort_by(|(a, an), (b, bn)| bn.cmp(an).then_with(|| a.cmp(b)));
    let mut lines: Vec<String> = v.iter().take(MAX_PAIR_LINES).map(|((f, t), n)| format!("subs twterms pair {f} -> {t} x{n}")).collect();
    if v.len() > MAX_PAIR_LINES {
        lines.push(format!("subs twterms pair ... {} more", v.len() - MAX_PAIR_LINES));
    }
    lines
}

/// The subtitle language is Traditional Chinese (REQ-PLAY-057). Case does not matter.
/// `zh-Hans`, `zh-CN`, plain `zh`, other languages and unknown names (for example a `--subs`
/// file named `subs.vtt`) are not.
pub fn eligible(lang: &str) -> bool {
    matches!(lang.to_ascii_lowercase().as_str(), "zh-hant" | "zh-tw" | "zh-hk" | "zh-hant-tw" | "zh-hant-hk")
}

/// One dictionary entry: the replacement, and whether it comes from `subs_twterms.tsv`.
struct Entry {
    to: String,
    user: bool,
}

/// One conversion stage: longest match from left to right.
#[derive(Default)]
struct Stage {
    map: HashMap<String, Entry>,
    /// Longest key in characters.
    max: usize,
}

impl Stage {
    fn insert(&mut self, key: &str, to: &str, user: bool) {
        self.max = self.max.max(key.chars().count());
        self.map.insert(key.to_string(), Entry { to: to.to_string(), user });
    }

    /// Add an OpenCC dictionary file: `key<Tab>value [value...]`, the first value is used.
    /// `#` lines and empty lines are skipped. A key already in the stage is overwritten.
    fn load_opencc(&mut self, text: &str) {
        for line in text.lines() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('\t')
                && let Some(v) = v.split(' ').next()
                && !k.is_empty()
                && !v.is_empty()
            {
                self.insert(k, v, false);
            }
        }
    }

    /// Call `f` for each piece of `s`, in order: a match (`Some(entry)`) or one character
    /// without a match (`None`).
    fn scan<'a>(&'a self, s: &'a str, mut f: impl FnMut(&'a str, Option<&'a Entry>)) {
        let bounds: Vec<usize> = s.char_indices().map(|(i, _)| i).chain(std::iter::once(s.len())).collect();
        let n = bounds.len() - 1;
        let mut i = 0;
        while i < n {
            let hit = (1..=self.max.min(n - i)).rev().find_map(|len| {
                let key = &s[bounds[i]..bounds[i + len]];
                self.map.get(key).map(|e| (len, key, e))
            });
            match hit {
                Some((len, key, e)) => {
                    f(key, Some(e));
                    i += len;
                }
                None => {
                    f(&s[bounds[i]..bounds[i + 1]], None);
                    i += 1;
                }
            }
        }
    }

    /// Convert `s` into `out`. Returns the changed characters of `s`. Counts each changed word
    /// in `pairs`, if given.
    fn apply(&self, s: &str, out: &mut String, mut pairs: Option<&mut Pairs>) -> usize {
        let mut changed = 0;
        self.scan(s, |src, e| match e {
            Some(e) => {
                if e.to != src {
                    changed += src.chars().count();
                    count(&mut pairs, src, &e.to);
                }
                out.push_str(&e.to);
            }
            None => out.push_str(src),
        });
        changed
    }
}

/// The converter: OpenCC `t2twp` and the tables of `subs_twterms.tsv`.
pub struct Converter {
    phrases: Stage,
    variants: Stage,
}

impl Converter {
    /// Build from the OpenCC files in the program and the table text `tables` (the format of
    /// `subs_twterms.tsv`). Error: the line number of a bad table line (no content).
    pub fn new(tables: &str) -> Result<Converter, String> {
        let mut phrases = Stage::default();
        phrases.load_opencc(TW_PHRASES);
        for (no, line) in tables.lines().enumerate() {
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let f: Vec<&str> = line.split('\t').collect();
            match f.as_slice() {
                ["add", k, v] if !k.is_empty() && !v.is_empty() => phrases.insert(k, v, true),
                ["keep", k] if !k.is_empty() => phrases.insert(k, k, true),
                _ => return Err(format!("subs_twterms.tsv line {}: use add<Tab>word<Tab>Taiwan word or keep<Tab>word", no + 1)),
            }
        }
        // opencc-js group order: the first file wins on the same key, so load it last.
        let mut variants = Stage::default();
        variants.load_opencc(TW_VARIANTS);
        variants.load_opencc(TW_VARIANTS_PHRASES);
        Ok(Converter { phrases, variants })
    }

    /// OpenCC only: no supplement or exception table.
    #[cfg(test)]
    fn opencc_only() -> Converter {
        Converter::new("").unwrap()
    }

    /// Convert `s`. Returns the text and the changed characters of `s`.
    pub fn convert(&self, s: &str) -> (String, usize) {
        self.convert_counting(s, None)
    }

    /// As `convert`; also counts each changed word in `pairs`, if given. A changed word is the
    /// unit of one match: a whole phrase of a longest match is one pair. Exception words do not
    /// change, so they are not counted.
    pub fn convert_counting(&self, s: &str, mut pairs: Option<&mut Pairs>) -> (String, usize) {
        let mut out = String::with_capacity(s.len() + 8);
        // Stage 1 output that stage 2 still converts.
        let mut open = String::new();
        let mut changed = 0;
        self.phrases.scan(s, |src, e| match e {
            Some(e) if e.user => {
                changed += self.variants.apply(&open, &mut out, pairs.as_deref_mut());
                open.clear();
                if e.to != src {
                    changed += src.chars().count();
                    count(&mut pairs, src, &e.to);
                }
                out.push_str(&e.to);
            }
            Some(e) => {
                if e.to != src {
                    changed += src.chars().count();
                    count(&mut pairs, src, &e.to);
                }
                open.push_str(&e.to);
            }
            None => open.push_str(src),
        });
        changed += self.variants.apply(&open, &mut out, pairs);
        (out, changed)
    }

    /// The cues of `track` with the text of each span converted. Returns them and the changed
    /// characters. Counts each changed word in `pairs`, if given.
    pub fn convert_cues(&self, track: &Track, mut pairs: Option<&mut Pairs>) -> (Vec<Cue>, usize) {
        let mut changed = 0;
        let cues = track
            .cues()
            .iter()
            .map(|c| {
                let mut c = c.clone();
                for span in c.lines.iter_mut().flatten() {
                    let (t, n) = self.convert_counting(&span.text, pairs.as_deref_mut());
                    span.text = t;
                    changed += n;
                }
                c
            })
            .collect();
        (cues, changed)
    }
}

/// The converter of the program, built once.
fn converter() -> &'static Converter {
    static C: OnceLock<Converter> = OnceLock::new();
    // The table is in the program and checked by the tests (`tables_in_program_parse`).
    C.get_or_init(|| Converter::new(TABLES).expect("subs_twterms.tsv"))
}

/// When `lang` is Traditional Chinese: convert `track` once and keep the result next to the
/// original (`Track::alt`). Logs one line: `subs twterms on lang=<lang> changed=<n>` when the
/// conversion is on, `subs twterms off lang=<lang>` when it is off. Other languages: no change,
/// no log. With the word pair log option on, the pairs are counted and kept
/// (`Track::alt_pairs`), and `log_state` prints them.
pub fn apply(track: &mut Track, lang: &str) {
    if !eligible(lang) {
        return;
    }
    let mut pairs = log_pairs().then(Pairs::new);
    let (cues, changed) = converter().convert_cues(track, pairs.as_mut());
    if let Err(e) = track.set_alt(cues, changed) {
        eprintln!("[subs] warning: twterms not used: {e}");
        return;
    }
    if let Some(p) = pairs {
        track.set_alt_pairs(pair_lines(&p));
    }
    log_state(lang, track);
}

/// The log lines for the state of a converted track: `subs twterms on ...` and, with the word
/// pair log option, its pairs (REQ-PLAY-064); or `subs twterms off ...` (no pairs).
pub fn log_state(lang: &str, track: &Track) {
    if enabled() {
        eprintln!("[subs] subs twterms on lang={lang} changed={}", track.alt_changed());
        for l in track.alt_pairs() {
            eprintln!("[subs] {l}");
        }
    } else {
        eprintln!("[subs] subs twterms off lang={lang}");
    }
}

/// `--sub-twterms <value>` from the command line, set once by `init`.
static ARG_VALUE: OnceLock<Option<String>> = OnceLock::new();

/// The word pair log option, set once by `init`. Not set (unit tests): off.
static LOG_PAIRS: OnceLock<bool> = OnceLock::new();

/// Take `--sub-twterms <value>` and `--sub-twterms-log` out of `args` (they work for every
/// command) and keep them for `enabled` and `log_pairs`. Call once at start, before any track
/// is loaded. A missing value of `--sub-twterms` counts as not valid (warning, next source).
pub fn init(args: &mut Vec<String>) {
    // The flag first: `--sub-twterms --sub-twterms-log` must not take it as the value.
    let flag = take_flag(args);
    let _ = ARG_VALUE.set(take_arg(args));
    let env = crate::userenv::lookup(LOG_ENV);
    let (on, warning) = resolve_log(flag, env.as_ref().map(|(k, v)| (k.as_str(), v.as_str())));
    if let Some(w) = warning {
        eprintln!("warning: {w}");
    }
    let _ = LOG_PAIRS.set(on);
}

/// The word pair log option is on (REQ-PLAY-064). Default off.
pub fn log_pairs() -> bool {
    LOG_PAIRS.get().copied().unwrap_or(false)
}

/// Remove each `--sub-twterms-log` from `args`. True when there was one.
fn take_flag(args: &mut Vec<String>) -> bool {
    let n = args.len();
    args.retain(|a| a != LOG_ARG);
    args.len() != n
}

/// The word pair log option from its sources (REQ-PLAY-064): `--sub-twterms-log` on; else the
/// environment (`env`: variable name and value) `1` on, `0` off, other values a warning and
/// off; else off. It is never saved.
fn resolve_log(flag: bool, env: Option<(&str, &str)>) -> (bool, Option<String>) {
    if flag {
        return (true, None);
    }
    match env {
        Some((_, "1")) => (true, None),
        Some((_, "0")) | None => (false, None),
        Some((k, v)) => (false, Some(format!("{k}={v:?}: use 1 or 0; the word pair log is off"))),
    }
}

/// Remove each `--sub-twterms <value>` from `args`; the last value wins.
fn take_arg(args: &mut Vec<String>) -> Option<String> {
    let mut value = None;
    while let Some(i) = args.iter().position(|a| a == ARG) {
        args.remove(i);
        value = Some(if i < args.len() { args.remove(i) } else { String::new() });
    }
    value
}

fn state() -> &'static AtomicBool {
    static ON: OnceLock<AtomicBool> = OnceLock::new();
    ON.get_or_init(|| {
        // Unit tests never read the user's settings or environment.
        if cfg!(test) {
            return AtomicBool::new(true);
        }
        let arg = ARG_VALUE.get().cloned().flatten();
        let env = crate::userenv::lookup(ENV);
        let saved = load_saved();
        let (on, warnings) = resolve(arg.as_deref(), env.as_ref().map(|(k, v)| (k.as_str(), v.as_str())), saved);
        for w in warnings {
            eprintln!("warning: {w}");
        }
        AtomicBool::new(on)
    })
}

/// The conversion is on (REQ-PLAY-059). The first call reads the sources.
pub fn enabled() -> bool {
    state().load(Ordering::Relaxed)
}

/// The panel switch: on or off now, and saved in `settings.json` for the next play. A save
/// error is logged (no file content); the switch still works for this play.
pub fn set_enabled(on: bool) {
    state().store(on, Ordering::Relaxed);
    let path = crate::settings::file();
    let r = crate::settings::Settings::load(&path).and_then(|mut s| {
        s.set_bool(SETTING, on);
        s.save(&path)
    });
    if let Err(e) = r {
        eprintln!("[subs] warning: cannot save the twterms setting: {e}");
    }
}

/// The choice saved by the panel switch.
fn load_saved() -> Option<bool> {
    match crate::settings::Settings::load(&crate::settings::file()) {
        Ok(s) => s.bool(SETTING),
        Err(e) => {
            eprintln!("[subs] warning: settings.json not used: {e}");
            None
        }
    }
}

/// The setting from its sources, first valid one wins: command line `on`/`off`, environment
/// `1`/`0` (`env`: variable name and value), the saved choice, default on. Returns the
/// warnings for values that are not valid.
fn resolve(arg: Option<&str>, env: Option<(&str, &str)>, saved: Option<bool>) -> (bool, Vec<String>) {
    let mut warnings = Vec::new();
    if let Some(v) = arg {
        match v {
            "on" => return (true, warnings),
            "off" => return (false, warnings),
            _ => warnings.push(format!("{ARG} {v:?}: use on or off; the next setting is used")),
        }
    }
    if let Some((k, v)) = env {
        match v {
            "1" => return (true, warnings),
            "0" => return (false, warnings),
            _ => warnings.push(format!("{k}={v:?}: use 1 or 0; the next setting is used")),
        }
    }
    (saved.unwrap_or(true), warnings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::subs;
    use std::time::Instant;

    const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/subs/twterms");

    fn fixture(name: &str) -> String {
        std::fs::read_to_string(format!("{DIR}/{name}")).unwrap()
    }

    /// Sentences of a corpus file: no `#` lines, no empty lines.
    fn sentences(text: &str) -> Vec<String> {
        text.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).map(String::from).collect()
    }

    /// `input.txt` and `expected.txt`, line by line.
    fn corpus() -> Vec<(String, String)> {
        let input = sentences(&fixture("input.txt"));
        let expected = sentences(&fixture("expected.txt"));
        assert_eq!(input.len(), expected.len());
        input.into_iter().zip(expected).collect()
    }

    /// A WebVTT track with one cue per sentence, 2 s each.
    fn vtt(lines: &[String]) -> String {
        let mut s = String::from("WEBVTT\n\n");
        for (i, l) in lines.iter().enumerate() {
            s.push_str(&format!("{:02}:{:02}.000 --> {:02}:{:02}.500 line:80% position:40% align:start\n{l}\n\n", i * 2 / 60, i * 2 % 60, (i * 2 + 1) / 60, (i * 2 + 1) % 60));
        }
        s
    }

    fn text(c: &Cue) -> String {
        c.lines.iter().map(|l| l.iter().map(|s| s.text.as_str()).collect::<String>()).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn twterms_tables_in_program_parse() {
        let c = Converter::new(TABLES).unwrap();
        assert!(c.phrases.map.values().filter(|e| e.user).count() >= 5);
    }

    #[test]
    fn twterms_bad_table_line_is_error_without_content() {
        let e = Converter::new("add\tSECRET").err().unwrap();
        assert!(e.contains("line 1") && !e.contains("SECRET"), "{e}");
        assert!(Converter::new("drop\tx").is_err());
        assert!(Converter::new("keep\t").is_err());
    }

    /// The OpenCC part gives the same text as opencc-js 1.4.2 (`from: 't', to: 'twp'`) on the
    /// corpus and on extra sentences (variants, phrase exceptions, a character above U+FFFF).
    #[test]
    fn twterms_opencc_matches_opencc_js() {
        let c = Converter::opencc_only();
        let mut n = 0;
        for line in sentences(&fixture("opencc-js-1.4.2.tsv")) {
            let (input, want) = line.split_once('\t').unwrap();
            assert_eq!(c.convert(input).0, want, "{input}");
            n += 1;
        }
        assert!(n >= 33, "{n}");
    }

    /// REQ-PLAY-058 (a) to (e): each sentence gives the expected text; (e) stays as it is.
    #[test]
    fn twterms_corpus_matches_expected() {
        let c = converter();
        for (input, want) in corpus() {
            assert_eq!(c.convert(&input).0, want, "{input}");
        }
        // (e): the last 9 sentences do not change.
        for (input, want) in corpus().iter().rev().take(9) {
            assert_eq!(input, want);
        }
        assert_eq!(c.convert("打開文件夾").0, "開啟資料夾");
        assert_eq!(c.convert("文件").0, "文件");
    }

    /// REQ-PLAY-058: a new exception word in the table works with no program change; without
    /// the `點贊` line, `點贊` is not converted.
    #[test]
    fn twterms_table_edits_need_no_code() {
        assert_eq!(converter().convert("請安裝軟件").0, "請安裝軟體");
        let more = format!("{TABLES}\nkeep\t軟件\n");
        let c = Converter::new(&more).unwrap();
        assert_eq!(c.convert("請安裝軟件").0, "請安裝軟件");
        let less: String = TABLES.lines().filter(|l| !l.starts_with("add\t點贊")).map(|l| format!("{l}\n")).collect();
        let c = Converter::new(&less).unwrap();
        assert_eq!(c.convert("別忘了點贊").0, "別忘了點贊");
        assert_eq!(converter().convert("別忘了點贊").0, "別忘了按讚");
    }

    /// REQ-PLAY-057 (1), (2): the corpus as a track in each language.
    #[test]
    fn twterms_by_language() {
        let (input, expected): (Vec<String>, Vec<String>) = corpus().into_iter().unzip();
        let parsed = subs::parse(&vtt(&input)).unwrap();
        for lang in ["zh-Hant", "zh-TW", "zh-HK", "ZH-hant", "zh-Hant-TW", "zh-hant-hk"] {
            let mut t = parsed.clone();
            apply(&mut t, lang);
            let got: Vec<String> = t.alt().expect(lang).iter().map(text).collect();
            assert_eq!(got, expected, "{lang}");
            assert!(t.alt_changed() > 0);
            // The original stays.
            assert_eq!(t.cues().iter().map(text).collect::<Vec<_>>(), input);
        }
        for lang in ["zh-Hans", "zh-CN", "zh", "en", "subs", ""] {
            let mut t = parsed.clone();
            apply(&mut t, lang);
            assert!(t.alt().is_none(), "{lang}");
            assert_eq!(t.at_alt(0.5, true)[0].lines, parsed.at(0.5)[0].lines);
        }
    }

    /// REQ-PLAY-057 (3): only span text changes; tags, times and positions stay.
    #[test]
    fn twterms_keeps_tags_times_positions() {
        let src = "WEBVTT\n\n1\n00:00:01.000 --> 00:00:02.500 line:10% position:30% align:end\n<i>軟件</i>和<b>網絡</b>\n<i><b>視頻</b></i>\n";
        let mut t = subs::parse(src).unwrap();
        apply(&mut t, "zh-TW");
        let (a, c) = (&t.alt().unwrap()[0], &t.cues()[0]);
        assert_eq!((a.start, a.end, a.line, a.position, &a.align), (c.start, c.end, c.line, c.position, &c.align));
        let style = |c: &Cue| c.lines.iter().map(|l| l.iter().map(|s| (s.italic, s.bold)).collect::<Vec<_>>()).collect::<Vec<_>>();
        assert_eq!(style(a), style(c));
        assert_eq!(a.lines[0][0].text, "軟體");
        assert!(a.lines[0][0].italic);
        assert_eq!(text(a), "軟體和網路\n影片");
        assert_eq!(t.alt_changed(), 6);
        // Shown on and off at the same time point.
        assert_eq!(text(t.at_alt(1.5, true)[0]), "軟體和網路\n影片");
        assert_eq!(text(t.at_alt(1.5, false)[0]), "軟件和網絡\n視頻");
        assert!(t.at_alt(2.6, true).is_empty());
    }

    /// REQ-PLAY-057 (4): a `--subs` file named `zh-TW.vtt` converts, `subs.vtt` does not (the
    /// file stem is the language).
    #[test]
    fn twterms_subs_file_name() {
        let file = format!("{DIR}/zh-TW.vtt");
        let stem = |p: &str| std::path::Path::new(p).file_stem().unwrap().to_str().unwrap().to_string();
        let mut t = subs::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
        apply(&mut t, &stem(&file));
        assert!(t.alt().unwrap().iter().any(|c| text(c).contains("軟體")));
        assert!(t.cues().iter().any(|c| text(c).contains("軟件")));
        let mut t = subs::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
        apply(&mut t, &stem("dir/subs.vtt"));
        assert!(t.alt().is_none());
    }

    /// REQ-PLAY-057 (5): 1000 cues convert in 200 ms or less in a release build, so 1500 cues
    /// take 300 ms or less. The same input runs 3 times and the shortest run is judged: load
    /// only makes a run longer. The dictionary is built before the clock starts.
    #[test]
    fn twterms_speed() {
        let (input, _): (Vec<String>, Vec<String>) = corpus().into_iter().unzip();
        let lines: Vec<String> = (0..1500).map(|i| format!("{}，{}", input[i % input.len()], input[(i * 7) % input.len()])).collect();
        let t = subs::parse(&vtt(&lines)).unwrap();
        assert_eq!(t.cues().len(), 1500);
        let c = converter();
        let mut runs = [0.0f64; 3];
        let mut changed = 0;
        for r in runs.iter_mut() {
            let start = Instant::now();
            let (cues, n) = c.convert_cues(&t, None);
            *r = start.elapsed().as_secs_f64() * 1000.0;
            assert_eq!(cues.len(), 1500);
            changed = n;
        }
        let min = runs.iter().cloned().fold(f64::INFINITY, f64::min);
        eprintln!(
            "twterms speed: 1500 cues, changed={changed}, runs={:.1}/{:.1}/{:.1} ms, min={min:.1} ms",
            runs[0], runs[1], runs[2]
        );
        if !cfg!(debug_assertions) {
            assert!(min <= 300.0, "min {min:.1} ms");
        }
    }

    /// REQ-PLAY-059: command line > environment > saved > default on; values that are not
    /// valid warn and go to the next source.
    #[test]
    fn twterms_setting_sources() {
        let env = |v| Some(("OMNIPLAY_SUB_TWTERMS", v));
        assert_eq!(resolve(None, None, None), (true, vec![]));
        assert!(!resolve(Some("off"), None, None).0);
        assert!(!resolve(None, env("0"), None).0);
        assert!(resolve(Some("on"), env("0"), Some(false)).0);
        assert!(!resolve(None, None, Some(false)).0);
        assert!(resolve(None, env("1"), Some(false)).0);
        let (on, w) = resolve(Some("abc"), None, None);
        assert!(on);
        assert!(w[0].contains("--sub-twterms") && w[0].contains("on or off"), "{w:?}");
        let (on, w) = resolve(Some("abc"), env("x"), Some(false));
        assert!(!on);
        assert_eq!(w.len(), 2);
        assert!(w[1].contains("OMNIPLAY_SUB_TWTERMS") && w[1].contains("1 or 0"), "{w:?}");
    }

    /// Pairs of `lines`, as one cue each, through the program converter.
    fn pairs_of(lines: &[&str]) -> Vec<String> {
        let lines: Vec<String> = lines.iter().map(|s| s.to_string()).collect();
        let t = subs::parse(&vtt(&lines)).unwrap();
        let mut p = Pairs::new();
        converter().convert_cues(&t, Some(&mut p));
        pair_lines(&p)
    }

    /// REQ-PLAY-064 (1): counts, highest first.
    #[test]
    fn twterms_pairs_counted_and_sorted() {
        assert_eq!(pairs_of(&["請安裝軟件", "這個視頻", "<i>軟件</i>更新"]), ["subs twterms pair 軟件 -> 軟體 x2", "subs twterms pair 視頻 -> 影片 x1"]);
    }

    /// REQ-PLAY-064 (2), lead decision on issue #353: one dictionary match is one pair, never
    /// split into single characters. `服務器` is one entry: 1 pair. `打開文件夾` is two entries
    /// (`打開`, `文件夾`): 2 pairs.
    #[test]
    fn twterms_pairs_one_per_dictionary_match() {
        assert_eq!(pairs_of(&["服務器"]), ["subs twterms pair 服務器 -> 伺服器 x1"]);
        assert_eq!(pairs_of(&["打開文件夾"]), ["subs twterms pair 打開 -> 開啟 x1", "subs twterms pair 文件夾 -> 資料夾 x1"]);
    }

    /// REQ-PLAY-064 (3): exception words do not change and are not listed.
    #[test]
    fn twterms_pairs_skip_exceptions() {
        assert!(pairs_of(&["這個項目的質量很好"]).is_empty());
        assert!(pairs_of(&["no change"]).is_empty());
    }

    /// REQ-PLAY-064 (4): at most 100 pair lines, then `... <rest> more`.
    #[test]
    fn twterms_pairs_limit() {
        let p: Pairs = (0..101).map(|i| ((format!("w{i:03}"), format!("t{i:03}")), 1)).collect();
        let lines = pair_lines(&p);
        assert_eq!(lines.len(), 101);
        assert_eq!(lines[0], "subs twterms pair w000 -> t000 x1");
        assert_eq!(lines[99], "subs twterms pair w099 -> t099 x1");
        assert_eq!(lines[100], "subs twterms pair ... 1 more");
        let p: Pairs = (0..100).map(|i| ((format!("w{i:03}"), "t".to_string()), 1)).collect();
        assert_eq!(pair_lines(&p).len(), 100);
        assert!(pair_lines(&Pairs::new()).is_empty());
    }

    /// REQ-PLAY-064 (5): same count, original in Unicode order.
    #[test]
    fn twterms_pairs_tie_unicode_order() {
        let p: Pairs = [(("視頻", "影片"), 1), (("軟件", "軟體"), 1), (("網絡", "網路"), 3)].into_iter().map(|((f, t), n)| ((f.to_string(), t.to_string()), n)).collect();
        assert!('視' < '軟');
        assert_eq!(pair_lines(&p), ["subs twterms pair 網絡 -> 網路 x3", "subs twterms pair 視頻 -> 影片 x1", "subs twterms pair 軟件 -> 軟體 x1"]);
    }

    /// Counting does not change the conversion result; option off (unit tests): no pairs kept.
    #[test]
    fn twterms_pairs_same_result_and_off_by_default() {
        let (input, _): (Vec<String>, Vec<String>) = corpus().into_iter().unzip();
        let t = subs::parse(&vtt(&input)).unwrap();
        let mut p = Pairs::new();
        let counted = converter().convert_cues(&t, Some(&mut p));
        let plain = converter().convert_cues(&t, None);
        assert_eq!(counted.1, plain.1);
        assert_eq!(counted.0.iter().map(text).collect::<Vec<_>>(), plain.0.iter().map(text).collect::<Vec<_>>());
        assert!(!p.is_empty());
        assert!(!log_pairs());
        let mut t = t;
        apply(&mut t, "zh-TW");
        assert!(t.alt_changed() > 0 && t.alt_pairs().is_empty());
    }

    /// REQ-PLAY-064: flag on; environment 1 on, 0 off, other values warn and off; default off.
    #[test]
    fn twterms_log_option_sources() {
        let env = |v| Some(("OMNIPLAY_SUB_TWTERMS_LOG", v));
        assert_eq!(resolve_log(false, None), (false, None));
        assert_eq!(resolve_log(true, None), (true, None));
        assert_eq!(resolve_log(true, env("0")), (true, None));
        assert_eq!(resolve_log(false, env("1")), (true, None));
        assert_eq!(resolve_log(false, env("0")), (false, None));
        let (on, w) = resolve_log(false, env("abc"));
        assert!(!on);
        assert!(w.unwrap().contains("OMNIPLAY_SUB_TWTERMS_LOG"));
        let mut a: Vec<String> = ["test-play", "--sub-twterms-log", "--subs", "x.vtt", "--sub-twterms-log"].map(String::from).to_vec();
        assert!(take_flag(&mut a));
        assert_eq!(a, ["test-play", "--subs", "x.vtt"]);
        assert!(!take_flag(&mut a));
    }

    #[test]
    fn twterms_arg_is_taken_out() {
        let mut a: Vec<String> = ["test-play", "5", "--sub-twterms", "off", "--subs", "x.vtt"].map(String::from).to_vec();
        assert_eq!(take_arg(&mut a).as_deref(), Some("off"));
        assert_eq!(a, ["test-play", "5", "--subs", "x.vtt"]);
        let mut a: Vec<String> = ["test-play", "--sub-twterms"].map(String::from).to_vec();
        assert_eq!(take_arg(&mut a).as_deref(), Some(""));
        assert_eq!(a, ["test-play"]);
        assert_eq!(take_arg(&mut a), None);
    }
}
