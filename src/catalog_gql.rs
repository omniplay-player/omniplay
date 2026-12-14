//! Netflix catalog search over GraphQL (DEF-SEARCH, issue #81). Design: docs/catalog/api.md 2.5.
//!
//! Netflix moved search from the shakti Falcor path `search.byTerm` to a GraphQL persisted
//! query. This module only builds the request and reads the response; `catalog.rs` sends it
//! with its `Http` layer (retries, fault injection, `/browse` refresh). Error messages never
//! contain the response body, cookies, `authURL` or the profile guid.

use crate::msl::{Cookies, Site, UA};
use serde_json::{json, Value};

pub(crate) const URL: &str = "https://web.prod.cloud.netflix.com/graphql";
pub(crate) const SEARCH_OPERATION: &str = "SearchPageQueryResults";
/// Persisted query id of `SearchPageQueryResults`. This is a constant of the Netflix web UI
/// (seen in 2026-08/09), not of a public API: a new web UI build can drop it. Netflix then
/// answers with a GraphQL `errors` entry (for example `PERSISTED_QUERY_NOT_FOUND`) or a non-200
/// status, and `Catalog::search` returns `catalog: API error: search: GraphQL error: <code>` or
/// `... search: GraphQL HTTP <code>`, never an empty result. A new id must come from the web UI.
pub(crate) const SEARCH_QUERY_ID: &str = "8d902979-56f2-4886-8c16-f8910f6b52ee";
pub(crate) const SEARCH_QUERY_VERSION: u32 = 102;
/// `pageSize` of the web UI request.
const PAGE_SIZE: u32 = 48;
/// Characters of a GraphQL error code or message kept in an error.
const ERROR_CHARS: usize = 80;

/// Headers of a GraphQL request. Optional browser headers are sent only when `/browse` had them.
pub(crate) fn headers(site: &Site, cookies: &Cookies) -> Vec<(&'static str, String)> {
    let mut h = vec![
        ("User-Agent", UA.to_string()),
        ("Cookie", cookies.header()),
        ("Accept", "*/*".to_string()),
        ("Content-Type", "application/json".to_string()),
        ("Origin", "https://www.netflix.com".to_string()),
        ("Referer", "https://www.netflix.com/browse".to_string()),
        ("x-netflix.nq.stack", "prod".to_string()),
        ("x-netflix.request.client.user.guid", site.profile_guid.clone()),
    ];
    for (k, v) in [
        ("X-Netflix.browserVersion", &site.browser_version),
        ("X-Netflix.osName", &site.os_name),
        ("X-Netflix.osVersion", &site.os_version),
        ("X-Netflix.uiVersion", &site.ui_version),
    ] {
        if !v.is_empty() {
            h.push((k, v.clone()));
        }
    }
    h
}

/// A random UUID v4 string (the per-request `options.session.id`).
fn uuid_v4() -> String {
    let mut b: [u8; 16] = rand::random();
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

fn boxart(artwork_type: &str, width: u32, height: u32, badge: bool) -> Value {
    let mut features = json!({"fallbackStrategy": "STILL"});
    if badge {
        features["topContentTypeBadge"] = json!(true);
    }
    json!({"artworkType": artwork_type, "dimension": {"width": width, "height": height}, "features": features})
}

/// `options` of the search request: what kinds of sections and entities this client can show.
fn search_options() -> Value {
    let entities = json!({
        "pinotStandardBoxshot": {"base": {"canHandleEntityKinds": ["VIDEO"]}},
        "pinotStandardCloudAppIcon": {"base": {"canHandleEntityKinds": ["GAME"]}},
        "pinotStandardMobileAppIcon": {"base": {"canHandleEntityKinds": ["GAME"]}},
        "pinotStandardDestination": {"base": {"canHandleEntityKinds": ["GENERIC_CONTAINER"]}}
    });
    let gallery = |e: &Value| json!({"base": {"capabilitiesByEntityTreatment": e, "maxTotalEntities": 300}});
    json!({
        "pageCapabilities": {"base": {
            "canHandlePlayingCloudGames": false,
            "capabilitiesBySection": {
                "pinotGallery": {"base": {"capabilitiesBySectionTreatment": {
                    "pinotCreatorHome": gallery(&entities),
                    "pinotStandard": gallery(&entities)
                }}},
                "pinotList": {"base": {"capabilitiesBySectionTreatment": {
                    "pinotSuggestions": {"base": {
                        "capabilitiesByEntityTreatment": {"pinotSuggestion": {"base": {"canHandleEntityKinds":
                            ["AUTOCOMPLETE", "VIDEO", "CHARACTER", "GENERIC_CONTAINER", "GENRE", "PERSON"]}}},
                        "maxTotalEntities": 100
                    }}
                }}}
            },
            "maxTotalSections": 2
        }},
        "session": {"id": uuid_v4()}
    })
}

/// JSON body of a `SearchPageQueryResults` request (first page). `term` is sent as is.
pub(crate) fn search_body(term: &str) -> String {
    json!({
        "operationName": SEARCH_OPERATION,
        "variables": {
            "imageParamsForStandardBoxart": boxart("BOXSHOT", 300, 420, false),
            "imageParamsForCloudGameBoxart": boxart("GAME_CLOUD_BOXART_HORIZONTAL_INCOMPATIBLE", 342, 192, true),
            "imageParamsForMobileGameBoxart": boxart("GAME_ICON_BOXART_HORIZONTAL_CARD", 342, 192, true),
            "pageSize": PAGE_SIZE,
            "options": search_options(),
            "searchTerm": term,
            "selectedSuggestionId": null,
            "endCursor": null
        },
        "extensions": {"persistedQuery": {"id": SEARCH_QUERY_ID, "version": SEARCH_QUERY_VERSION}}
    })
    .to_string()
}

/// Why a 200 answer gave no id list. The strings are safe to show (no response values but the
/// first `ERROR_CHARS` characters of a GraphQL error code or message).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum GqlError {
    /// The body is not JSON, or has no `data.page`.
    Parse(String),
    /// The body has a non-empty `errors` list.
    Errors(String),
}

fn short(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(ERROR_CHARS).collect()
}

fn edges<'a>(v: &'a Value, list: &str) -> impl Iterator<Item = &'a Value> {
    v.get(list).and_then(|l| l.get("edges")).and_then(Value::as_array).into_iter().flatten().filter_map(|e| e.get("node"))
}

fn video_id(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))
}

/// The title ids of a search answer, in answer order, without duplicates: the `Movie` and
/// `Show` entities of the `PinotGallerySection` sections. Games, genres and people are skipped.
pub(crate) fn parse_search(text: &str) -> Result<Vec<u64>, GqlError> {
    let v: Value = serde_json::from_str(text).map_err(|_| GqlError::Parse("response is not JSON".into()))?;
    if let Some(errs) = v.get("errors").and_then(Value::as_array).filter(|e| !e.is_empty()) {
        let what: Vec<String> = errs
            .iter()
            .map(|e| {
                let code = e.get("extensions").and_then(|x| x.get("code")).and_then(Value::as_str);
                short(code.or_else(|| e.get("message").and_then(Value::as_str)).unwrap_or("unknown"))
            })
            .collect();
        return Err(GqlError::Errors(short(&what.join(", "))));
    }
    let page = v.get("data").and_then(|d| d.get("page")).filter(|p| p.is_object());
    let page = page.ok_or_else(|| GqlError::Parse("no data.page".into()))?;
    let mut ids = Vec::new();
    for section in edges(page, "sections").filter(|s| s.get("__typename").and_then(Value::as_str) == Some("PinotGallerySection")) {
        for node in edges(section, "entities") {
            let Some(e) = node.get("unifiedEntity") else { continue };
            if !matches!(e.get("__typename").and_then(Value::as_str), Some("Movie" | "Show")) {
                continue;
            }
            if let Some(id) = e.get("videoId").and_then(video_id).filter(|id| !ids.contains(id)) {
                ids.push(id);
            }
        }
    }
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuid_v4_format() {
        let u = uuid_v4();
        assert_eq!(u.len(), 36);
        assert_eq!(&u[14..15], "4");
        assert!(matches!(&u[19..20], "8" | "9" | "a" | "b"), "{u}");
        assert_ne!(u, uuid_v4());
    }

    #[test]
    fn errors_are_short_and_clean() {
        let long = "x".repeat(500);
        let body = json!({"errors": [{"message": format!("{long}\nsecret")}], "data": null}).to_string();
        let Err(GqlError::Errors(m)) = parse_search(&body) else { panic!() };
        assert_eq!(m.chars().count(), ERROR_CHARS);
        assert!(!m.contains('\n'));
        let body = json!({"errors": [{"message": "m", "extensions": {"code": "PERSISTED_QUERY_NOT_FOUND"}}]}).to_string();
        assert_eq!(parse_search(&body), Err(GqlError::Errors("PERSISTED_QUERY_NOT_FOUND".into())));
        assert_eq!(parse_search("<html>"), Err(GqlError::Parse("response is not JSON".into())));
        assert_eq!(parse_search("{\"data\":{}}"), Err(GqlError::Parse("no data.page".into())));
    }
}
