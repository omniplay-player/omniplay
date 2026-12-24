//! The 最新熱門 page of the Netflix catalog (UX-NAV-NEW, REQ-UX-060 (2), lead decision 176 point 1,
//! `docs/qa/NF-OBS-BATCH1.md` item 67, `docs/design/UX-NAV-NEW.md`).
//!
//! The web page reads its first rows from the Falcor cache in the page (`netflix.falcorCache`) and
//! the others with one Falcor `pathEvaluator` request when it is scrolled. This module has the
//! parts that need no network: the cache of the page, the 3 `path` values of the request and the
//! rows of both answers. `Catalog::latest` and `Catalog::latest_more` send the 2 requests.
//!
//! - The page: GET `/latest`. `lolomoByCategory.comingSoon` is a ref to `locos.<loco id>`; the
//!   ranks 0 to 3 of that loco are the first rows (`CACHED_ROWS`), no other request.
//! - The next rows: ranks 4 to 50, in one request with the 3 paths of the web page. The
//!   `CLCSInterstitialLolomo` request of the web page is not sent (omniplay does not use its answer).
//! - Nothing here logs. The callers log counts only: no title, no id.

use crate::catalog::{field, get_path, item_summary_title, list_entries, parse_title, ref_id, ref_path, resolve, Row, RowId, TitleRef};
use serde_json::{json, Value};

/// The rows of the page that come with the page (ranks 0 to 3).
pub const CACHED_ROWS: usize = 4;
/// The last rank of the request for the next rows (the web page asks for 4 to 50).
pub const LAST_RANK: usize = 50;
/// The last item of a row in the request (the web page asks for 0 to 20).
pub const LAST_ITEM: usize = 20;
/// `GenreMore::page_id` of the next rows starts with this, then the loco id.
pub const MORE_PREFIX: &str = "locos:";

/// The first rows of the page and the loco that the next rows are asked for. `loco` None: the
/// page has no loco id, so there are no next rows.
#[derive(Debug, Clone, PartialEq)]
pub struct Latest {
    pub loco: Option<String>,
    pub rows: Vec<Row>,
}

/// `\xNN` is a JS escape and not a JSON one: turn it into `\u00NN`.
fn unescape_js(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 3 < b.len() && b[i + 1] == b'x' && b[i + 2].is_ascii_hexdigit() && b[i + 3].is_ascii_hexdigit() {
            out.push_str("\\u00");
            out.push_str(&s[i + 2..i + 4]);
            i += 4;
        } else if b[i] == b'\\' && i + 1 < b.len() {
            // Any other escape stays as it is, with the character after it (`\\x41` is a
            // backslash and `x41`, not an escape).
            let n = s[i + 1..].chars().next().map_or(1, char::len_utf8);
            out.push_str(&s[i..i + 1 + n]);
            i += 1 + n;
        } else {
            let n = s[i..].chars().next().map_or(1, char::len_utf8);
            out.push_str(&s[i..i + n]);
            i += n;
        }
    }
    out
}

/// The `netflix.falcorCache` object of a page. None: the page has none.
pub fn falcor_cache(html: &str) -> Option<Result<Value, serde_json::Error>> {
    const KEY: &str = "netflix.falcorCache";
    let at = html.find(KEY)? + KEY.len();
    let rest = html[at..].trim_start().strip_prefix('=')?.trim_start();
    let end = rest.find("</script>")?;
    let text = rest[..end].trim_end().trim_end_matches(';').trim_end();
    Some(serde_json::from_str(&unescape_js(text)))
}

/// The loco id of the page: the `locos` ref of `lolomoByCategory.comingSoon`. The value can also
/// be a list of such refs (the first one counts).
fn loco_id(g: &Value) -> Option<String> {
    let node = g.get("lolomoByCategory")?.get("comingSoon")?;
    let of = |v: &Value| ref_path(v).filter(|p| p.len() == 2 && p[0] == "locos").map(|p| p[1].clone());
    of(node).or_else(|| list_entries(g, node).into_iter().find_map(|(_, e)| of(e)))
}

/// The row of list `list` at `rank`: its name and context from `componentSummary`, its titles
/// (at most `per_row`). None: a row without titles.
fn row_of(g: &Value, list: &Value, rank: usize, list_id: String, per_row: usize) -> Option<Row> {
    // The titles are under `page.0` in the answer of the request; the cache of the page may
    // have them in the list itself.
    let items_of = list.get("page").and_then(|p| p.get("0")).and_then(|p| resolve(g, p)).unwrap_or(list);
    let items: Vec<TitleRef> = list_entries(g, items_of)
        .into_iter()
        .filter_map(|(_, e)| ref_id(e).and_then(|id| item_summary_title(g, id)).or_else(|| parse_title(g, e)))
        .take(per_row)
        .collect();
    if items.is_empty() {
        return None;
    }
    let sum = field(g, list, "componentSummary");
    let text = |k: &str| sum.and_then(|s| s.get(k)).and_then(Value::as_str).unwrap_or_default().to_string();
    Some(Row { rank, id: RowId { generation: 0, list_id }, context: text("context"), name: text("displayName"), length: items.len(), items })
}

/// The rows at `ranks` of `loco`, in rank order. A rank without a list or without titles is left out.
fn rows_at(g: &Value, loco: &str, ranks: std::ops::Range<usize>, per_row: usize) -> Vec<Row> {
    let Some(node) = get_path(g, &["locos", loco]) else { return Vec::new() };
    ranks
        .filter_map(|rank| {
            let entry = node.get(rank.to_string())?;
            let list_id = ref_path(entry).and_then(|p| p.last().cloned()).unwrap_or_else(|| format!("{loco}-{rank}"));
            row_of(g, resolve(g, entry)?, rank, list_id, per_row)
        })
        .collect()
}

/// The first rows of a `/latest` page (ranks 0 to 3 of the loco of `lolomoByCategory.comingSoon`).
/// Err: the page has no readable `falcorCache` (the text only says which part).
pub fn parse_page(html: &str, per_row: usize) -> Result<Latest, &'static str> {
    let g = falcor_cache(html).ok_or("no falcorCache")?.map_err(|_| "falcorCache is not JSON")?;
    let loco = loco_id(&g);
    let rows = loco.as_deref().map(|l| rows_at(&g, l, 0..CACHED_ROWS, per_row)).unwrap_or_default();
    Ok(Latest { loco, rows })
}

/// The 3 `path` values of the web page for the rows 4 to 50 of `loco`: the summaries of the rows,
/// the `itemSummary` of items 0 to 20 and their `reference` fields.
pub fn more_paths(loco: &str) -> Vec<Value> {
    let ranks = json!({"from": CACHED_ROWS, "to": LAST_RANK});
    let items = json!({"from": 0, "to": LAST_ITEM});
    vec![
        json!(["locos", loco, ranks, "componentSummary"]),
        json!(["locos", loco, ranks, "page", 0, items, "itemSummary"]),
        json!(["locos", loco, ranks, "page", 0, items, "reference", ["availability", "episodeCount", "inRemindMeList", "queue", "summary"]]),
    ]
}

/// The rows 4 to 50 of the `jsonGraph` that `more_paths(loco)` gave.
pub fn parse_more(g: &Value, loco: &str, per_row: usize) -> Vec<Row> {
    rows_at(g, loco, CACHED_ROWS..LAST_RANK + 1, per_row)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCO: &str = "NES_0123456789ABCDEFGHIJKLMNOPQRST_p_1234567890123";

    /// A video node with an `itemSummary` atom, as the web page gives it.
    fn video(id: u64) -> Value {
        json!({"itemSummary": {"$type": "atom", "value": {"title": format!("t{id}"), "type": "movie", "boxArt": {"url": format!("https://img.invalid/{id}.jpg"), "width": 665, "height": 375}}}})
    }

    /// `n` rows from `first` rank on: list `L<rank>`, 3 titles each.
    fn graph(first: usize, n: usize, nested: bool) -> Value {
        let (mut loco, mut lists, mut videos) = (serde_json::Map::new(), serde_json::Map::new(), serde_json::Map::new());
        for r in first..first + n {
            let lid = format!("L{r}");
            let ids: Vec<u64> = (0..3).map(|i| 1000 + r as u64 * 10 + i).collect();
            let entries: serde_json::Map<String, Value> = ids.iter().enumerate().map(|(i, id)| (i.to_string(), json!({"$type": "ref", "value": ["videos", id.to_string()]}))).collect();
            let mut list = serde_json::Map::new();
            list.insert("componentSummary".into(), json!({"$type": "atom", "value": {"context": "comingSoon", "displayName": format!("row{r}"), "length": 3}}));
            if nested {
                list.insert("page".into(), json!({"0": entries}));
            } else {
                list.extend(entries);
            }
            lists.insert(lid.clone(), Value::Object(list));
            loco.insert(r.to_string(), json!({"$type": "ref", "value": ["lists", lid]}));
            for id in ids {
                videos.insert(id.to_string(), video(id));
            }
        }
        json!({"lolomoByCategory": {"comingSoon": {"$type": "ref", "value": ["locos", LOCO]}}, "locos": {LOCO: loco}, "lists": lists, "videos": videos})
    }

    fn html(cache: &Value) -> String {
        format!("<html><script>netflix.falcorCache = {};</script></html>", cache)
    }

    #[test]
    fn page_gives_loco_id_and_first_4_rows() {
        // 6 rows in the cache: only ranks 0 to 3 are rows of the page (the rest comes by request).
        let p = parse_page(&html(&graph(0, 6, false)), 20).unwrap();
        assert_eq!(p.loco.as_deref(), Some(LOCO));
        assert_eq!(p.rows.iter().map(|r| (r.rank, r.name.as_str(), r.items.len())).collect::<Vec<_>>(), [(0, "row0", 3), (1, "row1", 3), (2, "row2", 3), (3, "row3", 3)]);
        assert_eq!(p.rows[0].context, "comingSoon");
        assert_eq!(p.rows[1].items[0].id, "1010");
        assert_eq!(p.rows[0].id.list_id, "L0");
        // `per_row` cuts the row.
        assert_eq!(parse_page(&html(&graph(0, 6, false)), 2).unwrap().rows[0].items.len(), 2);
    }

    #[test]
    fn page_reads_the_js_escapes_and_a_nested_page_node() {
        let mut g = graph(0, 4, true);
        g["lists"]["L0"]["componentSummary"]["value"]["displayName"] = json!("a");
        // `\x62` is a JS escape for `b`; `\\x62` is a backslash and `x62`.
        let text = html(&g).replace("\"displayName\":\"a\"", "\"displayName\":\"a\\x62\\\\x62\"");
        let p = parse_page(&text, 20).unwrap();
        assert_eq!(p.rows.len(), 4);
        assert_eq!(p.rows[0].name, "ab\\x62");
    }

    #[test]
    fn page_without_cache_or_loco() {
        assert_eq!(parse_page("<html></html>", 20), Err("no falcorCache"));
        assert_eq!(parse_page("<script>netflix.falcorCache = {oops};</script>", 20), Err("falcorCache is not JSON"));
        let p = parse_page(&html(&json!({"locos": {}})), 20).unwrap();
        assert_eq!((p.loco, p.rows.len()), (None, 0), "no comingSoon: no rows and nothing to ask for");
    }

    /// The `path` values are the 3 of the web page (`docs/qa/NF-OBS-BATCH1.md` item 67): the keys
    /// and the ranges, and no `CLCSInterstitialLolomo`.
    #[test]
    fn more_paths_are_the_web_ones() {
        let p = more_paths(LOCO);
        assert_eq!(
            p,
            vec![
                json!(["locos", LOCO, {"from": 4, "to": 50}, "componentSummary"]),
                json!(["locos", LOCO, {"from": 4, "to": 50}, "page", 0, {"from": 0, "to": 20}, "itemSummary"]),
                json!(["locos", LOCO, {"from": 4, "to": 50}, "page", 0, {"from": 0, "to": 20}, "reference", ["availability", "episodeCount", "inRemindMeList", "queue", "summary"]]),
            ]
        );
        assert!(!serde_json::to_string(&p).unwrap().contains("CLCSInterstitialLolomo"));
    }

    #[test]
    fn more_rows_are_ranks_4_and_up() {
        let g = graph(4, 2, true);
        let rows = parse_more(&g, LOCO, 20);
        assert_eq!(rows.iter().map(|r| (r.rank, r.name.as_str())).collect::<Vec<_>>(), [(4, "row4"), (5, "row5")]);
        assert_eq!(rows[1].items.len(), 3);
        // Ranks 0 to 3 are not in this answer.
        assert!(parse_more(&graph(0, 4, true), LOCO, 20).is_empty());
    }
}
