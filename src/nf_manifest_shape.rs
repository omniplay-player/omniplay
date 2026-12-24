//! TD-NF-MANIFEST-LOG: the shape of the intro / default-audio fields of a feature manifest.
//!
//! Prints key paths and types only. A value is printed for numbers, and for the strings of
//! `audioTrackId` / `defaultTrack` when they are short and made of safe characters. Nothing else
//! (URLs, keys, tokens, other strings, object contents) is ever printed.

use serde_json::Value;

/// Key-name fragments that are reported (case-insensitive).
const KEYS: [&str; 9] = ["intro", "credit", "recap", "skip", "marker", "offset", "recommended", "audiotrackid", "defaulttrack"];
/// Deepest level (root keys are level 1) that is looked at.
const MAX_DEPTH: usize = 4;
/// Most field lines; more matches are only counted.
const MAX_LINES: usize = 40;
/// Longest `audioTrackId` / `defaultTrack` string that is printed.
const MAX_VALUE_LEN: usize = 80;

fn matches(key: &str) -> bool {
    let k = key.to_ascii_lowercase();
    KEYS.iter().any(|p| k.contains(p))
}

fn is_track_key(key: &str) -> bool {
    let k = key.to_ascii_lowercase();
    k.contains("audiotrackid") || k.contains("defaulttrack")
}

fn type_name(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn safe_id(s: &str) -> bool {
    s.len() <= MAX_VALUE_LEN && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | ';' | '.' | '_' | '-'))
}

fn walk(v: &Value, path: &str, depth: usize, out: &mut Vec<String>) {
    match v {
        Value::Object(map) => {
            if depth > MAX_DEPTH {
                return;
            }
            for (k, child) in map {
                let p = if path.is_empty() { k.clone() } else { format!("{path}.{k}") };
                if matches(k) {
                    out.push(field_line(k, &p, child));
                }
                walk(child, &p, depth + 1, out);
            }
        }
        Value::Array(items) => {
            if depth > MAX_DEPTH {
                return;
            }
            let p = format!("{path}[]");
            for child in items {
                walk(child, &p, depth + 1, out);
            }
        }
        _ => {}
    }
}

fn field_line(key: &str, path: &str, v: &Value) -> String {
    let mut line = format!("[nfmanifest] key={path} type={}", type_name(v));
    match v {
        Value::Number(n) => line.push_str(&format!(" value={n}")),
        Value::String(s) if is_track_key(key) => {
            if safe_id(s) {
                line.push_str(&format!(" value={s}"));
            } else {
                line.push_str(" value=?");
            }
        }
        _ => {}
    }
    line
}

/// The lines to print for one manifest: at most `MAX_LINES` field lines, then `more=<n>`.
pub fn shape_lines(manifest: &Value) -> Vec<String> {
    let mut all = Vec::new();
    walk(manifest, "", 1, &mut all);
    if all.len() > MAX_LINES {
        let more = all.len() - MAX_LINES;
        all.truncate(MAX_LINES);
        all.push(format!("[nfmanifest] more={more}"));
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn prints_shape_and_safe_values_only() {
        let m = json!({
            "movieId": 1,
            "recommendedMedia": {"audioTrackId": "en;2;ENG;1", "other": "https://x.example/a?token=abc"},
            "alt": {"audioTrackId": "has space"},
            "skipContent": {"intro": 12500, "creditsOffset": 3600, "url": "https://secret.example/k"},
            "viewable": {"introUrl": "https://secret.example/intro", "hasRecap": true},
            "a": {"b": {"c": {"d": {"intro": 7}}}},
        });
        let l = shape_lines(&m).join("\n");
        assert!(l.contains("key=recommendedMedia type=object"), "{l}");
        assert!(l.contains("key=recommendedMedia.audioTrackId type=string value=en;2;ENG;1"), "{l}");
        assert!(l.contains("key=alt.audioTrackId type=string value=?"), "{l}");
        assert!(l.contains("key=skipContent.intro type=number value=12500"), "{l}");
        assert!(l.contains("key=skipContent.creditsOffset type=number value=3600"), "{l}");
        assert!(l.contains("key=viewable.introUrl type=string") && !l.contains("introUrl type=string value"), "{l}");
        assert!(l.contains("key=viewable.hasRecap type=bool"), "{l}");
        assert!(!l.contains("http") && !l.contains("secret") && !l.contains("token"), "{l}");
        assert!(!l.contains("has space"), "{l}");
        assert!(!l.contains("key=a.b.c.d.intro"), "depth 5 must not print: {l}");
    }

    #[test]
    fn depth_four_is_printed() {
        let m = json!({"a": {"b": {"c": {"intro": 7}}}});
        assert_eq!(shape_lines(&m), vec!["[nfmanifest] key=a.b.c.intro type=number value=7"]);
    }

    #[test]
    fn arrays_use_brackets() {
        let m = json!({"tracks": [{"defaultTrack": "a-1"}, {"defaultTrack": true}]});
        let l = shape_lines(&m);
        assert_eq!(l[0], "[nfmanifest] key=tracks[].defaultTrack type=string value=a-1");
        assert_eq!(l[1], "[nfmanifest] key=tracks[].defaultTrack type=bool");
    }

    #[test]
    fn long_track_id_is_hidden() {
        let m = json!({"audioTrackId": "a".repeat(81)});
        assert_eq!(shape_lines(&m), vec!["[nfmanifest] key=audioTrackId type=string value=?"]);
    }

    #[test]
    fn truncates_after_forty_lines() {
        let mut o = serde_json::Map::new();
        for i in 0..45 {
            o.insert(format!("intro{i:02}"), json!(i));
        }
        let l = shape_lines(&Value::Object(o));
        assert_eq!(l.len(), 41);
        assert_eq!(l[40], "[nfmanifest] more=5");
    }
}
