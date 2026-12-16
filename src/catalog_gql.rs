//! Netflix catalog search over GraphQL (DEF-SEARCH, issue #81). Design: docs/catalog/api.md 2.5.
//!
//! Netflix moved search from the shakti Falcor path `search.byTerm` to a GraphQL persisted
//! query. The request copies the web UI of 2026-12-17 (DEF-NF-WEB-ORDER-SEARCH, issue #280). This module only builds the request and reads the response; `catalog.rs` sends it
//! with its `Http` layer (retries, fault injection, `/browse` refresh). Error messages never
//! contain the response body, cookies, `authURL` or the profile guid.

use crate::catalog::{Kind, TitleRef};
use crate::msl::{Cookies, Site, UA};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub(crate) const URL: &str = "https://web.prod.cloud.netflix.com/graphql";
pub(crate) const SEARCH_OPERATION: &str = "SearchPageQueryResults";
/// Persisted query id of `SearchPageQueryResults`. This is a constant of the Netflix web UI
/// (seen 2026-12-17, docs/qa/DEF-NF-WEB-ORDER-obs.md O2, O3), not of a public API: a new web UI
/// build can drop it. Netflix then answers with a GraphQL `errors` entry (for example
/// `PERSISTED_QUERY_NOT_FOUND`) or a non-200 status, and `Catalog::search` returns
/// `catalog: API error: search: GraphQL error: <code>` or `... search: GraphQL HTTP <code>`, never
/// an empty result and never a retry with an older id. A new id must come from the web UI.
pub(crate) const SEARCH_QUERY_ID: &str = "2904779b-8938-46ca-90c9-94a45527e40e";
pub(crate) const SEARCH_QUERY_VERSION: u32 = 102;
/// `variables` of the web UI request, as qa recorded them on 2026-12-17
/// (docs/qa/DEF-NF-WEB-ORDER-obs.md O3 item 1). `search_body` replaces only `searchTerm` (`<詞>`)
/// and `options.session.id` (`<uuid>`). Do not drop or change other fields: the service picks and
/// orders the results by the capabilities declared here (docs/triage/DEF-NF-WEB-ORDER.md 8.1).
const SEARCH_VARIABLES: &str = r#"{
 "enableTheming": false,
 "includeSearchDestinationCards": false,
 "fetchHighResCards": false,
 "channelsCardV2Enabled": false,
 "loceEnabled": true,
 "imageParamsForSportClipStill": {
  "artworkType": "SPORTS_CLIP_STILL",
  "dimension": {
   "width": 342,
   "height": 192,
   "scaleStrategy": "COVER"
  },
  "features": {
   "graybox": false
  }
 },
 "imageParamsForSportClipStillHighRes": {
  "artworkType": "SPORTS_CLIP_STILL",
  "dimension": {
   "width": 665,
   "height": 375,
   "scaleStrategy": "COVER"
  },
  "features": {
   "graybox": false
  }
 },
 "imageParamsForPodcastEpisodicStill": {
  "artworkType": "SEGMENT_STILL",
  "dimension": {
   "width": 342,
   "height": 192,
   "scaleStrategy": "COVER"
  },
  "features": {
   "graybox": false
  }
 },
 "imageParamsForPodcastEpisodicStillHighRes": {
  "artworkType": "SEGMENT_STILL",
  "dimension": {
   "width": 665,
   "height": 375,
   "scaleStrategy": "COVER"
  },
  "features": {
   "graybox": false
  }
 },
 "imageParamsForPodcastEpisodicLogo": {
  "artworkType": "LOGO_UNBRANDED_HORIZONTAL",
  "dimension": {
   "width": 600,
   "height": 160,
   "scaleStrategy": "CONTAIN"
  },
  "features": {
   "tone": "LIGHT"
  }
 },
 "imageParamsForRankedBoxart": {
  "artworkType": "BOXSHOT",
  "dimension": {
   "width": 426,
   "height": 607
  },
  "features": {
   "fallbackStrategy": "STILL",
   "suppressTop10Badge": true
  }
 },
 "imageParamsForContinueWatchingBoxart": {
  "artworkType": "SDP",
  "dimension": {
   "width": 342,
   "height": 192
  },
  "features": {
   "fallbackStrategy": "STILL"
  }
 },
 "imageParamsForContinueWatchingBoxartHighRes": {
  "artworkType": "SDP",
  "dimension": {
   "width": 665,
   "height": 375
  },
  "features": {
   "fallbackStrategy": "STILL"
  }
 },
 "imageParamsForCharacterCircle": {
  "artworkType": "SQUAREHEADSHOT_1000x1000",
  "dimension": {
   "width": 200,
   "height": 200
  },
  "formats": [
   "WEBP",
   "JPG",
   "PNG"
  ]
 },
 "imageParamsForChannel": {
  "artworkType": "CHANNEL_TILE_BACKGROUND",
  "dimension": {
   "width": 342,
   "height": 192
  },
  "formats": [
   "WEBP",
   "JPG",
   "PNG"
  ]
 },
 "imageParamsForChannelLogo": {
  "artworkType": "CHANNEL_LOGO_COLOR_CROPPED",
  "dimension": {
   "height": 44
  },
  "formats": [
   "WEBP",
   "PNG"
  ]
 },
 "imageParamsForEntryPointBackground": {
  "artworkType": "MLP_ENTRY_POINT_BACKGROUND",
  "dimension": {
   "width": 1024
  },
  "features": {
   "fallbackStrategy": "STILL"
  }
 },
 "imageParamsForEntryPointLogo": {
  "artworkType": "LOGO_STACKED_CROPPED",
  "dimension": {
   "height": 260
  },
  "formats": [
   "WEBP",
   "JPG",
   "PNG"
  ]
 },
 "imageParamsForEntryPointSectionBackground": {
  "artworkType": "MLP_BACKGROUND_SHARED",
  "dimension": {
   "width": 3840
  },
  "formats": [
   "WEBP",
   "JPG",
   "PNG"
  ]
 },
 "includeEntryPointSectionBackground": false,
 "carouselPageSize": 18,
 "carouselAfterCursor": null,
 "carouselVersion": null,
 "imageParamsForStandardBoxart": {
  "artworkType": "SDP",
  "dimension": {
   "width": 342,
   "height": 192
  },
  "features": {
   "enableLockBadgeChecks": true,
   "fallbackStrategy": "STILL"
  }
 },
 "imageParamsForCloudGameBoxart": {
  "artworkType": "GAME_CLOUD_BOXART_HORIZONTAL_INCOMPATIBLE",
  "dimension": {
   "width": 342,
   "height": 192
  },
  "features": {
   "fallbackStrategy": "STILL",
   "topContentTypeBadge": true
  }
 },
 "imageParamsForMobileGameBoxart": {
  "artworkType": "GAME_ICON_BOXART_HORIZONTAL_CARD",
  "dimension": {
   "width": 342,
   "height": 192
  },
  "features": {
   "fallbackStrategy": "STILL",
   "topContentTypeBadge": true
  }
 },
 "imageParamsForStandardBoxartHighRes": {
  "artworkType": "SDP",
  "dimension": {
   "width": 665,
   "height": 375
  },
  "features": {
   "fallbackStrategy": "STILL",
   "enableLockBadgeChecks": true
  }
 },
 "imageParamsForCloudGameBoxartHighRes": {
  "artworkType": "GAME_CLOUD_BOXART_HORIZONTAL_INCOMPATIBLE",
  "dimension": {
   "width": 665,
   "height": 375
  },
  "features": {
   "fallbackStrategy": "STILL",
   "topContentTypeBadge": true
  }
 },
 "imageParamsForMobileGameBoxartHighRes": {
  "artworkType": "APP_ICON",
  "dimension": {
   "width": 400,
   "height": 400
  },
  "formats": [
   "WEBP",
   "JPG",
   "PNG"
  ]
 },
 "pageSize": 48,
 "options": {
  "pageCapabilities": {
   "base": {
    "canHandlePlayingCloudGames": false,
    "capabilitiesBySection": {
     "pinotCarousel": {
      "base": {
       "capabilitiesBySectionTreatment": {
        "pinotEmpty": {},
        "pinotStandard": {
         "base": {
          "capabilitiesByEntityTreatment": {
           "pinotStandardBoxshot": {
            "base": {
             "canHandleEntityKinds": [
              "MOVIE",
              "SHOW",
              "EPISODE",
              "SEASON",
              "SUPPLEMENTAL",
              "SPORT_EVENT"
             ]
            }
           },
           "pinotRankedBoxshot": {
            "base": {
             "canHandleEntityKinds": [
              "MOVIE",
              "SHOW",
              "EPISODE",
              "SEASON",
              "SUPPLEMENTAL",
              "SPORT_EVENT"
             ]
            }
           },
           "pinotContinueWatching": {
            "base": {
             "canHandleEntityKinds": [
              "MOVIE",
              "SHOW",
              "EPISODE",
              "SEASON",
              "SUPPLEMENTAL",
              "SPORT_EVENT"
             ]
            }
           },
           "pinotStandardEpisodic": {
            "base": {
             "canHandleEntityKinds": [
              "MOVIE",
              "SHOW",
              "EPISODE",
              "SEASON",
              "SUPPLEMENTAL",
              "SPORT_EVENT"
             ]
            }
           },
           "pinotEpisodicPodcast": {
            "base": {
             "canHandleEntityKinds": [
              "MOVIE",
              "SHOW",
              "EPISODE",
              "SEASON",
              "SUPPLEMENTAL",
              "SPORT_EVENT"
             ]
            }
           },
           "pinotCuratedStandardEpisodic": {
            "base": {
             "canHandleEntityKinds": [
              "MOVIE",
              "SHOW",
              "EPISODE",
              "SEASON",
              "SUPPLEMENTAL",
              "SPORT_EVENT"
             ]
            }
           },
           "pinotCuratedPodcastEpisodic": {
            "base": {
             "canHandleEntityKinds": [
              "MOVIE",
              "SHOW",
              "EPISODE",
              "SEASON",
              "SUPPLEMENTAL",
              "SPORT_EVENT"
             ]
            }
           },
           "pinotTimelyStandardEpisodic": {
            "base": {
             "canHandleEntityKinds": [
              "MOVIE",
              "SHOW",
              "EPISODE",
              "SEASON",
              "SUPPLEMENTAL",
              "SPORT_EVENT"
             ]
            }
           },
           "pinotTimelyPodcastEpisodic": {
            "base": {
             "canHandleEntityKinds": [
              "MOVIE",
              "SHOW",
              "EPISODE",
              "SEASON",
              "SUPPLEMENTAL",
              "SPORT_EVENT"
             ]
            }
           },
           "pinotStandardCloudAppIcon": {
            "base": {
             "canHandleEntityKinds": [
              "GAME"
             ]
            }
           },
           "pinotStandardMobileAppIcon": {
            "base": {
             "canHandleEntityKinds": [
              "GAME"
             ]
            }
           }
          },
          "maxTotalEntities": 150
         }
        },
        "pinotCharacter": {
         "base": {
          "capabilitiesByEntityTreatment": {
           "pinotCharacterCircle": {
            "base": {
             "canHandleEntityKinds": [
              "CHARACTER"
             ]
            }
           }
          },
          "maxTotalEntities": 150
         }
        },
        "pinotEpisodicPodcast": {
         "base": {
          "capabilitiesByEntityTreatment": {
           "pinotEpisodicPodcast": {
            "base": {
             "canHandleEntityKinds": [
              "MOVIE",
              "SHOW",
              "EPISODE",
              "SEASON",
              "SUPPLEMENTAL",
              "SPORT_EVENT"
             ]
            }
           },
           "pinotCuratedPodcastEpisodic": {
            "base": {
             "canHandleEntityKinds": [
              "MOVIE",
              "SHOW",
              "EPISODE",
              "SEASON",
              "SUPPLEMENTAL",
              "SPORT_EVENT"
             ]
            }
           },
           "pinotTimelyPodcastEpisodic": {
            "base": {
             "canHandleEntityKinds": [
              "MOVIE",
              "SHOW",
              "EPISODE",
              "SEASON",
              "SUPPLEMENTAL",
              "SPORT_EVENT"
             ]
            }
           }
          },
          "maxTotalEntities": 150
         }
        },
        "pinotStandardChannel": {
         "base": {
          "capabilitiesByEntityTreatment": {
           "pinotStandardChannel": {
            "base": {
             "canHandleEntityKinds": [
              "CHANNEL"
             ]
            }
           }
          },
          "maxTotalEntities": 150
         }
        }
       }
      }
     },
     "pinotGallery": {
      "base": {
       "capabilitiesBySectionTreatment": {
        "pinotCreatorHome": {
         "base": {
          "capabilitiesByEntityTreatment": {
           "pinotStandardBoxshot": {
            "base": {
             "canHandleEntityKinds": [
              "MOVIE",
              "SHOW",
              "EPISODE",
              "SEASON",
              "SUPPLEMENTAL",
              "SPORT_EVENT"
             ]
            }
           },
           "pinotStandardCloudAppIcon": {
            "base": {
             "canHandleEntityKinds": [
              "GAME"
             ]
            }
           },
           "pinotStandardMobileAppIcon": {
            "base": {
             "canHandleEntityKinds": [
              "GAME"
             ]
            }
           },
           "pinotChannelBoxshot": {
            "base": {
             "canHandleEntityKinds": [
              "CHANNEL"
             ]
            }
           }
          },
          "maxTotalEntities": 300
         }
        },
        "pinotStandard": {
         "base": {
          "capabilitiesByEntityTreatment": {
           "pinotStandardBoxshot": {
            "base": {
             "canHandleEntityKinds": [
              "MOVIE",
              "SHOW",
              "EPISODE",
              "SEASON",
              "SUPPLEMENTAL",
              "SPORT_EVENT"
             ]
            }
           },
           "pinotStandardCloudAppIcon": {
            "base": {
             "canHandleEntityKinds": [
              "GAME"
             ]
            }
           },
           "pinotStandardMobileAppIcon": {
            "base": {
             "canHandleEntityKinds": [
              "GAME"
             ]
            }
           },
           "pinotChannelBoxshot": {
            "base": {
             "canHandleEntityKinds": [
              "CHANNEL"
             ]
            }
           }
          },
          "maxTotalEntities": 300
         }
        }
       }
      }
     },
     "pinotList": {
      "base": {
       "capabilitiesBySectionTreatment": {
        "pinotSuggestions": {
         "base": {
          "capabilitiesByEntityTreatment": {
           "pinotSuggestion": {
            "base": {
             "canHandleEntityKinds": [
              "AUTOCOMPLETE",
              "MOVIE",
              "SHOW",
              "EPISODE",
              "SEASON",
              "SUPPLEMENTAL",
              "SPORT_EVENT",
              "CHARACTER",
              "GENERIC_CONTAINER",
              "GENRE",
              "PERSON"
             ]
            }
           }
          },
          "maxTotalEntities": 100
         }
        }
       }
      }
     }
    },
    "maxTotalSections": 24
   },
   "canHandleComplexSectionId": true,
   "canSupportPreLaunchGames": true
  },
  "session": {
   "id": "<uuid>"
  }
 },
 "searchTerm": "<詞>",
 "endCursor": null,
 "eddEnabled": false
}"#;
/// Characters of a GraphQL error code or message kept in an error.
const ERROR_CHARS: usize = 80;
/// GraphQL entity kinds that are titles of the details page.
const TITLE_KINDS: [&str; 2] = ["Movie", "Show"];
/// Other GraphQL video kinds: kept only when Falcor `summary.type` is movie or show.
const OTHER_VIDEO_KINDS: [&str; 3] = ["Episode", "Season", "Supplemental"];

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

/// A random UUID v4 string.
fn uuid_v4() -> String {
    let mut b: [u8; 16] = rand::random();
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

/// `options.session.id`: made once per process, then the same for every search (the web UI keeps
/// one id across searches, docs/qa/DEF-NF-WEB-ORDER-obs.md O2 item 3).
fn session_id() -> &'static str {
    static ID: OnceLock<String> = OnceLock::new();
    ID.get_or_init(uuid_v4)
}

/// JSON body of a `SearchPageQueryResults` request (first page). `term` is sent as is.
pub(crate) fn search_body(term: &str) -> String {
    let mut variables: Value = serde_json::from_str(SEARCH_VARIABLES).expect("SEARCH_VARIABLES is JSON");
    variables["searchTerm"] = json!(term);
    variables["options"]["session"]["id"] = json!(session_id());
    json!({
        "operationName": SEARCH_OPERATION,
        "variables": variables,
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

/// What a search answer gave (`PinotGallerySection` sections only).
#[derive(Debug, Default, PartialEq)]
pub(crate) struct SearchIds {
    /// Ids of the video entities, in answer order, without duplicates.
    pub ids: Vec<u64>,
    /// The ids of `ids` that came as `Episode`, `Season` or `Supplemental`: `keep_titles` keeps
    /// them only when Falcor says movie or show.
    pub check: Vec<u64>,
    /// GraphQL kinds skipped (games, channels, sport events, ...) and their counts.
    pub skipped: BTreeMap<String, usize>,
}

impl SearchIds {
    /// Log line for the skipped GraphQL kinds: kind names and counts only, no titles or ids.
    pub(crate) fn skipped_log(&self) -> Option<String> {
        (!self.skipped.is_empty()).then(|| format!("[catalog] search: skipped GraphQL kinds: {}", counts(&self.skipped)))
    }
}

fn counts(m: &BTreeMap<String, usize>) -> String {
    m.iter().map(|(k, n)| format!("{k}={n}")).collect::<Vec<_>>().join(", ")
}

/// The video ids of a search answer: `Movie` and `Show` entities, and the `Episode`, `Season`
/// and `Supplemental` entities to check, in answer order, without duplicates. Other kinds are
/// counted in `skipped`. Entities without `unifiedEntity` (or without a video id) are ignored.
pub(crate) fn parse_search(text: &str) -> Result<SearchIds, GqlError> {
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
    let mut out = SearchIds::default();
    for section in edges(page, "sections").filter(|s| s.get("__typename").and_then(Value::as_str) == Some("PinotGallerySection")) {
        for node in edges(section, "entities") {
            let Some(e) = node.get("unifiedEntity") else { continue };
            let kind = e.get("__typename").and_then(Value::as_str).unwrap_or("unknown");
            let other = OTHER_VIDEO_KINDS.contains(&kind);
            if !other && !TITLE_KINDS.contains(&kind) {
                *out.skipped.entry(short(kind)).or_default() += 1;
                continue;
            }
            if let Some(id) = e.get("videoId").and_then(video_id).filter(|id| !out.ids.contains(id)) {
                out.ids.push(id);
                if other {
                    out.check.push(id);
                }
            }
        }
    }
    Ok(out)
}

/// Drops the titles of `check` ids whose Falcor kind is not movie or show (the details page only
/// handles these). Order is kept. Returns a log line with the dropped kind names and counts (no
/// titles or ids), or None when nothing was dropped.
pub(crate) fn keep_titles(items: &mut Vec<TitleRef>, check: &[u64]) -> Option<String> {
    let mut dropped = BTreeMap::new();
    items.retain(|t| {
        let checked = t.id.parse().is_ok_and(|id: u64| check.contains(&id));
        let keep = !checked || matches!(t.kind, Kind::Movie | Kind::Show);
        if !keep {
            *dropped.entry(t.kind.name().to_string()).or_default() += 1;
        }
        keep
    });
    (!dropped.is_empty()).then(|| format!("[catalog] search: skipped Falcor kinds: {}", counts(&dropped)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The JSON block of docs/qa/DEF-NF-WEB-ORDER-obs.md O3 item 1 (`variables` of the web UI).
    fn recorded_variables() -> Value {
        let doc = include_str!("../docs/qa/DEF-NF-WEB-ORDER-obs.md");
        let o3 = &doc[doc.find("### 1. `variables` 全文").expect("O3 item 1")..];
        let json = &o3[o3.find("```json\n").expect("json block") + 8..];
        serde_json::from_str(&json[..json.find("\n```").expect("block end")]).expect("recorded variables are JSON")
    }

    fn entity(kind: &str, id: Value) -> Value {
        json!({"node": {"__typename": "PinotStandardBoxshotEntityTreatment", "unifiedEntity": {"__typename": kind, "videoId": id}}})
    }

    fn answer(sections: Vec<(&str, Vec<Value>)>) -> String {
        let edges: Vec<Value> =
            sections.into_iter().map(|(t, es)| json!({"node": {"__typename": t, "entities": {"edges": es}}})).collect();
        json!({"data": {"page": {"sections": {"edges": edges}}}}).to_string()
    }

    fn title(id: u64, kind: Kind) -> TitleRef {
        TitleRef { id: id.to_string(), kind, title: format!("T{id}"), poster: None, runtime_s: None, bookmark_s: None }
    }

    #[test]
    fn uuid_v4_format() {
        let u = uuid_v4();
        assert_eq!(u.len(), 36);
        assert_eq!(&u[14..15], "4");
        assert!(matches!(&u[19..20], "8" | "9" | "a" | "b"), "{u}");
        assert_ne!(u, uuid_v4());
    }

    #[test]
    fn body_matches_web_ui() {
        let term = "愛情 a&b";
        let b: Value = serde_json::from_str(&search_body(term)).unwrap();
        assert_eq!(b["operationName"], "SearchPageQueryResults");
        assert_eq!(
            b["extensions"],
            json!({"persistedQuery": {"id": "2904779b-8938-46ca-90c9-94a45527e40e", "version": 102}})
        );
        let mut vars = b["variables"].clone();
        assert_eq!(vars["searchTerm"], term, "term sent as is");
        assert_eq!(vars["options"]["session"]["id"].as_str().unwrap().len(), 36);
        vars["searchTerm"] = json!("<詞>");
        vars["options"]["session"]["id"] = json!("<uuid>");
        let recorded = recorded_variables();
        assert_eq!(recorded.as_object().unwrap().len(), 34);
        assert_eq!(vars, recorded, "variables are the qa O3 record but searchTerm and session.id");
    }

    #[test]
    fn session_id_same_for_all_searches() {
        let id = |t: &str| serde_json::from_str::<Value>(&search_body(t)).unwrap()["variables"]["options"]["session"]["id"].clone();
        let (a, b) = (id("love"), id("愛情"));
        assert_eq!(a, b);
        let s = a.as_str().unwrap();
        assert_eq!((s.len(), &s[14..15]), (36, "4"), "{s}");
    }

    #[test]
    fn parse_keeps_video_kinds_in_order() {
        let text = answer(vec![
            ("PinotListSection", vec![entity("Movie", json!(9999))]),
            (
                "PinotGallerySection",
                vec![
                    entity("Show", json!(1)),
                    entity("Game", json!(2)),
                    entity("Episode", json!("3")),
                    entity("Movie", json!(4)),
                    entity("Game", json!(5)),
                    entity("Channel", json!(6)),
                    entity("Season", json!(7)),
                    entity("Supplemental", json!(8)),
                    entity("Show", json!(1)),
                    entity("Episode", json!(3)),
                    json!({"node": {"__typename": "PinotSuggestionEntityTreatment"}}),
                ],
            ),
        ]);
        let got = parse_search(&text).unwrap();
        assert_eq!(got.ids, vec![1, 3, 4, 7, 8]);
        assert_eq!(got.check, vec![3, 7, 8]);
        assert_eq!(got.skipped, BTreeMap::from([("Channel".into(), 1), ("Game".into(), 2)]));
        assert_eq!(got.skipped_log().as_deref(), Some("[catalog] search: skipped GraphQL kinds: Channel=1, Game=2"));
        assert_eq!(parse_search(&answer(vec![])).unwrap(), SearchIds::default());
        assert_eq!(SearchIds::default().skipped_log(), None);
    }

    #[test]
    fn keep_titles_by_falcor_kind() {
        // 1 Show and 4 Movie came as Movie/Show; 3, 7, 8, 9 came as Episode/Season/Supplemental.
        let mut items = vec![
            title(1, Kind::Show),
            title(3, Kind::Show),
            title(4, Kind::Movie),
            title(7, Kind::Season),
            title(8, Kind::Movie),
            title(9, Kind::Episode),
        ];
        let log = keep_titles(&mut items, &[3, 7, 8, 9]);
        let ids: Vec<&str> = items.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, ["1", "3", "4", "8"]);
        assert_eq!(log.as_deref(), Some("[catalog] search: skipped Falcor kinds: episode=1, season=1"));
        assert_eq!(keep_titles(&mut items, &[]), None);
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
