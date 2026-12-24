//! The 電影 and 影集 pages of Disney+ as grid pages (UX-NAV-DSN-GRID, REQ-UX-090, lead decision
//! 179, `docs/design/UX-NAV-DSN-GRID.md`).
//!
//! - Two requests, both `explore/v1.21` as the web client (`VERSION`); every other Disney+
//!   request of omniplay stays on `EXPLORE_VERSION`:
//!   - `page/<pageId>`: the page. Each `containers[]` entry of `type` `set` is a tab.
//!   - `set/<setId>`: the cards of one tab, `LIMIT` at a time. The query values come from the
//!     `params` of the container. The next batch has the key `after`, with the `next` of
//!     `cursorPagination` of the batch before **[不確定]**.
//! - No request is sent here for a tab that was read: the model keeps its cards
//!   (`browse_grid`).
//! - Log lines have counts only: no tab name, no title, no cursor.

use crate::catalog::{CatalogError, TitleRef};
use crate::disney_catalog::{str_at, title_ref, DisneyCatalog};
use crate::service::{NavPage, PageError};
use serde_json::Value;

type Res<T> = Result<T, CatalogError>;

/// `{version}` of the two grid requests (lead decision 179 point 1).
pub const VERSION: &str = "v1.21";
/// Cards of one `set` request (lead decision 179 point 2).
pub const LIMIT: u32 = 48;

/// The query keys of `getPage`, in the order of the web client. [不確定] `enhancedContainersLimit`
/// is 0 here: the containers of the grid pages have no items in the page reply (the tabs only).
const PAGE_QUERY: [(&str, &str); 3] = [("disableSmartFocus", "true"), ("enhancedContainersLimit", "0"), ("limit", "48")];

/// The query keys of `set`, in the order of the web client (docs/qa/NF-OBS-BATCH2.md item 70).
/// `limit` is `LIMIT`; the others are the `params` of the container.
const SET_KEYS: [&str; 8] = ["layoutId", "limit", "pageId", "pageResolutionId", "pageStyle", "setResolutionId", "setStyle", "skipEligibilityCheck"];

/// The page: its name, the text of an empty tab and the tabs.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct GridPage {
    /// `visuals.title`.
    pub title: String,
    /// `visuals.emptyState`: shown when a tab has no card.
    pub empty: String,
    pub tabs: Vec<GridTab>,
}

/// A tab of the page (a `set` container).
#[derive(Clone, Debug, PartialEq)]
pub struct GridTab {
    /// `visuals.name`.
    pub name: String,
    pub set: GridSetRef,
}

/// What a `set` request needs: the set id and the `params` of its container.
#[derive(Clone, Debug, PartialEq)]
pub struct GridSetRef {
    pub id: String,
    /// `(key, value)` of `params`, only the keys of `SET_KEYS`.
    pub params: Vec<(String, String)>,
}

/// One reply of `set`.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct GridSet {
    pub items: Vec<TitleRef>,
    /// `pagination.hasMore`.
    pub more: bool,
    /// `cursorPagination.next`: the `after` of the next request. None: the reply has none.
    pub next: Option<String>,
}

/// A JSON string, number or bool as the text of a query value.
fn scalar(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// The tabs and the texts of the `data.page` of a reply. A container that is not a `set`, or has
/// no id, is no tab. An empty name is kept (the tab is still there).
pub fn parse_page(page: &Value) -> GridPage {
    let tabs = page
        .get("containers")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|c| str_at(c, "/type") == Some("set"))
        .filter_map(|c| {
            let id = str_at(c, "/id").filter(|i| !i.is_empty())?;
            let params = SET_KEYS
                .iter()
                .filter(|k| **k != "limit")
                .filter_map(|k| scalar(c.pointer(&format!("/params/{k}"))?).map(|v| ((*k).to_string(), v)))
                .collect();
            Some(GridTab { name: str_at(c, "/visuals/name").unwrap_or_default().to_string(), set: GridSetRef { id: id.to_string(), params } })
        })
        .collect();
    // `emptyState` is a text; an object with a `text` is read too **[不確定]**.
    let empty = page.pointer("/visuals/emptyState").and_then(|e| e.as_str().or_else(|| str_at(e, "/text"))).unwrap_or_default().to_string();
    GridPage { title: str_at(page, "/visuals/title").unwrap_or_default().to_string(), empty, tabs }
}

/// The cards and the paging of the `data.set` of a reply. An item that is not a `view` card, or
/// that has no title, is left out.
pub fn parse_set(set: &Value) -> GridSet {
    let items = set
        .get("items")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|i| str_at(i, "/type").is_none_or(|t| t == "view"))
        .filter_map(title_ref)
        .collect();
    let next = set.pointer("/cursorPagination/next").and_then(scalar);
    GridSet { items, more: set.pointer("/pagination/hasMore").and_then(Value::as_bool).unwrap_or(false), next }
}

/// The query of `getPage`.
pub fn page_query() -> Vec<(&'static str, String)> {
    PAGE_QUERY.iter().map(|(k, v)| (*k, (*v).to_string())).collect()
}

/// The query of `set`: the keys of `SET_KEYS` with the values of `tab`, then `after` when there
/// is one. A key the container has no value for is left out (no value is made up).
pub fn set_query(tab: &GridSetRef, after: Option<&str>) -> Vec<(&'static str, String)> {
    let mut q: Vec<(&'static str, String)> = SET_KEYS
        .iter()
        .filter_map(|k| {
            if *k == "limit" {
                return Some((*k, LIMIT.to_string()));
            }
            tab.params.iter().find(|(pk, _)| pk == k).map(|(_, v)| (*k, v.clone()))
        })
        .collect();
    if let Some(a) = after {
        q.push(("after", a.to_string()));
    }
    q
}

/// The page ref of a top bar page that is a grid page: the same `getDeeplink` refs as the pages
/// of rows (`disney_catalog::page_ref`).
pub fn grid_ref(kind: NavPage) -> Option<&'static str> {
    match kind {
        NavPage::Shows | NavPage::Movies => crate::disney_catalog::page_ref(kind),
        _ => None,
    }
}

impl DisneyCatalog {
    /// `getDeeplink`, then `page/<pageId>` of `explore/v1.21`: the tabs of page `kind`.
    pub(crate) fn fetch_grid_page(&self, kind: NavPage) -> Result<GridPage, PageError> {
        let ref_id = grid_ref(kind).ok_or(PageError::Unsupported)?;
        let page_id = self.deeplink_page_id(ref_id)?;
        let url = self.url_with(VERSION, "getPage", &[("pageId", &page_id)], &page_query())?;
        let data = self.get("getPage", &url)?;
        let page = data.get("page").ok_or_else(|| CatalogError::Parse("getPage: no data.page".into()))?;
        Ok(parse_page(page))
    }

    /// `set/<id>` of `explore/v1.21`: the cards of `tab`, from `after` on.
    pub(crate) fn fetch_grid_set(&self, tab: &GridSetRef, after: Option<&str>) -> Res<GridSet> {
        let url = self.url_with(VERSION, "getSet", &[("setId", &tab.id)], &set_query(tab, after))?;
        let data = self.get("getSet", &url)?;
        let set = data.get("set").ok_or_else(|| CatalogError::Parse("getSet: no data.set".into()))?;
        Ok(parse_set(set))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn container(id: &str, name: &str) -> Value {
        json!({
            "type": "set", "id": id, "visuals": {"name": name}, "items": [],
            "params": {"pageStyle": "ps", "pageResolutionId": "pr", "setResolutionId": "sr", "setStyle": "ss", "skipEligibilityCheck": true, "pageId": "page-1", "layoutId": "ly"}
        })
    }

    #[test]
    fn page_tabs_in_order_with_params() {
        let page = json!({"visuals": {"title": "T", "emptyState": "nothing"}, "containers": [container("a", "A"), {"type": "hero", "id": "h"}, container("b", "B"), {"type": "set"}]});
        let p = parse_page(&page);
        assert_eq!((p.title.as_str(), p.empty.as_str()), ("T", "nothing"));
        let names: Vec<&str> = p.tabs.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["A", "B"], "only set containers with an id");
        assert_eq!(p.tabs[0].set.id, "a");
        assert!(p.tabs[0].set.params.contains(&("skipEligibilityCheck".into(), "true".into())), "a bool value is text");
        assert!(!p.tabs[0].set.params.iter().any(|(k, _)| k == "limit"));
    }

    /// The `set` request: the keys of the web client in its order, the values of the container.
    #[test]
    fn set_query_keys_without_and_with_after() {
        let tab = parse_page(&json!({"containers": [container("a", "A")]})).tabs.remove(0).set;
        fn keys<'a>(q: &[(&'a str, String)]) -> Vec<&'a str> {
            q.iter().map(|(k, _)| *k).collect()
        }
        let q = set_query(&tab, None);
        assert_eq!(keys(&q), ["layoutId", "limit", "pageId", "pageResolutionId", "pageStyle", "setResolutionId", "setStyle", "skipEligibilityCheck"]);
        let get = |k: &str| q.iter().find(|(x, _)| *x == k).map(|(_, v)| v.as_str());
        assert_eq!((get("limit"), get("pageId"), get("layoutId"), get("skipEligibilityCheck")), (Some("48"), Some("page-1"), Some("ly"), Some("true")));
        let q = set_query(&tab, Some("cur=1"));
        assert_eq!(keys(&q).last(), Some(&"after"));
        assert_eq!(q.last().map(|(_, v)| v.as_str()), Some("cur=1"));
        assert_eq!(q.len(), 9);
    }

    #[test]
    fn set_query_leaves_out_a_key_without_value() {
        let tab = GridSetRef { id: "a".into(), params: vec![("pageId".into(), "p".into())] };
        let keys: Vec<&str> = set_query(&tab, None).iter().map(|(k, _)| *k).collect();
        assert_eq!(keys, ["limit", "pageId"], "no value is made up");
    }

    #[test]
    fn page_query_keys() {
        let keys: Vec<&str> = page_query().iter().map(|(k, _)| *k).collect();
        assert_eq!(keys, ["disableSmartFocus", "enhancedContainersLimit", "limit"]);
    }

    fn card(id: &str) -> Value {
        json!({"type": "view", "id": id, "actions": [{"type": "browse", "pageId": format!("entity-{id}")}], "visuals": {"title": format!("t{id}"), "metastringParts": {"runtime": {"runtimeMs": 6000000}}}})
    }

    #[test]
    fn set_cards_and_paging() {
        let set = json!({"items": [card("1"), {"type": "other", "id": "x", "visuals": {"title": "x"}}, card("2")], "pagination": {"hasMore": true}, "cursorPagination": {"next": "NEXT"}});
        let s = parse_set(&set);
        let ids: Vec<&str> = s.items.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, ["entity-1", "entity-2"]);
        assert!(s.more);
        assert_eq!(s.next.as_deref(), Some("NEXT"));
        let last = parse_set(&json!({"items": [card("3")], "pagination": {"hasMore": false}, "cursorPagination": {}}));
        assert!(!last.more && last.next.is_none());
        assert_eq!(parse_set(&json!({})), GridSet::default());
    }

    #[test]
    fn empty_state_text_or_object() {
        assert_eq!(parse_page(&json!({"visuals": {"emptyState": {"text": "none"}}})).empty, "none");
        assert_eq!(parse_page(&json!({})).empty, "");
    }
}
