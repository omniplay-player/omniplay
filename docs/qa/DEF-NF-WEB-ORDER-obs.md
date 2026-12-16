# qa 觀察：DEF-NF-WEB-ORDER（O1、O2）

- **計畫：** `docs/triage/DEF-NF-WEB-ORDER.md` 第 4 節。lead 交接單 `wt/lead-build/qa-nf-web-order-obs.md`。
- **日期：** 2026-12-17 02:59～03:06
- **瀏覽器：** Netflix 測試瀏覽器 CDP 9336（無頭顯示）。設定檔和 UX-OBS-2 相同（第 2 個）。
- **omniplay：** `omniplay-rc`（v0.4.0，sha256 開頭 `7948add908d8798e`）。用 `catalog home 10 1` 與 `catalog search <詞>`，不用 `browse`：這 2 個指令印出排名稱與片名，`browse` 的 log 不寫排名稱。2 個都不播放。
- **播放：** 沒有播放。非預期進入播放頁：0 次。沒有用租約。
- **記錄：** 只記計畫列出的項目。輸出先在記憶體掃描，3 次都是 0 筆命中（persisted query 的 `id` 照例外）。排名稱中的設定檔名稱改成 `<設定檔>`。
- **腳本：** qa scratchpad 的 `uxobs/web_order.mjs`、`order/o1.sh`、`order/o2.sh`。

## O1 首頁

### 1～2. 內嵌的快取

| 項目 | 結果 |
|---|---|
| 位置 | 第 4 個內嵌 `<script>`（索引 3，共 8 個），長度 476939 字元 |
| 全域變數（記值） | `netflix.reactContext.models.graphql`，快取在 `netflix.reactContext.models.graphql.data` |
| `pinotBrowsePage` 的參數名稱 | `categoryId`、`options`（`ROOT_QUERY` 中 1 個） |
| 第 1 個 `PinotCarouselSection` 的欄位 | `__typename`、`_id`、`id`、`displayString`、`sectionTreatment`、`entities`、`loggingData`、`version`、`eventListeners` |
| 快取中的 `__typename` | `Genre`、`Query`、`ProfileIcon`、`Profile`、`Notification`、`Show`、`PinotContextualArtwork`、`PinotStandardBoxshotEntityTreatment`、`Episode`、`PinotCarouselSection`、`PinotContinueWatchingEntityTreatment`、`Movie`、`PinotPageUpdateAction`、`PinotDefaultBrowsePage` |

- 捲到底：49 排。

### 3. `FetchMoreSections`

- 6 次，都是 `POST /graphql`，HTTP 200。6 次的值都相同。

| 項目 | 值 |
|---|---|
| `extensions.persistedQuery.id`（記值） | `9c523c6d-5a35-4420-aa9e-369570afc52d` |
| `extensions.persistedQuery.version`（記值） | `102` |
| `sectionCount` | `8` |
| `pageSize` | `40` |
| `carouselPageSize` | `13` |

- 變數名稱（41 個）：`includeSearchDestinationCards`、`fetchHighResCards`、`channelsCardV2Enabled`、`pageSize`、`loceEnabled`、`enableTheming`、`pageId`、`sectionsAfterCursor`、`sectionCount`、`carouselPageSize`、`eddEnabled`、`includeEntryPointSectionBackground`，以及 29 個 `imageParamsFor` 開頭的變數。完整清單在 qa scratchpad 的 `order/o1.json`，名稱和 `docs/qa/UX-OBS-2.md` 第 6 項相同。

### 4. header 名稱

- `Network.requestWillBeSent` 的 19 個：`accept`、`content-type`、`referer`、`sec-ch-ua`、`sec-ch-ua-mobile`、`sec-ch-ua-model`、`sec-ch-ua-platform`、`sec-ch-ua-platform-version`、`user-agent`，與下表 10 個。
- `x-netflix.*` 的 10 個：

| header 名稱 |
|---|
| `x-netflix.context.app-version` |
| `x-netflix.context.hawkins-version` |
| `x-netflix.context.locales` |
| `x-netflix.context.operation-name` |
| `x-netflix.context.ui-flavor` |
| `x-netflix.request.attempt` |
| `x-netflix.request.client.context` |
| `x-netflix.request.id` |
| `x-netflix.request.originating.url` |
| `x-netflix.request.toplevel.uuid` |

- 送出時的完整 header（`requestWillBeSentExtraInfo`，6 次中 3 次取得）多 13 個：`:authority`、`:method`、`:path`、`:scheme`、`accept-encoding`、`accept-language`、`content-length`、`cookie`、`origin`、`priority`、`sec-fetch-dest`、`sec-fetch-mode`、`sec-fetch-site`。只記名稱。

### 5～6. 前 10 排的名稱

| # | 網頁版 03:00:01 | omniplay 03:00:21～03:00:26 | 網頁版重新整理 03:01:21 |
|---|---|---|---|
| 1 | 亞洲浪漫喜劇節目 | 國際節目 | 室友同樂夜首選 |
| 2 | 對抗強權電視戲劇 | `<設定檔>`，請繼續觀賞 | 因為您觀賞過《薛西弗斯的神話》 |
| 3 | `<設定檔>`，請繼續觀賞 | 鬼也動真情 | `<設定檔>`，請繼續觀賞 |
| 4 | 因為您觀賞過《薛西弗斯的神話》 | 因為您觀賞過《重生：最後的英雄》 | 亞洲浪漫時代經典 |
| 5 | 當你要和親家共度電影之夜 | 因為您觀賞過《嫉妒的化身》 | （空白，還沒載入） |
| 6 | 因為您觀賞過《月光下的異世界之旅》 | 因為您觀賞過《秘密森林》 | 因為您觀賞過《離婚律師申晟瀚》 |
| 7 | 因為您觀賞過《離婚律師申晟瀚》 | 因為您觀賞過《轉生為第七王子，隨心所欲的魔法學習之路》 | 韓國連環殺手節目 |
| 8 | 刺激的韓國電視戲劇 | 外國時光旅行電視戲劇 | 浪漫的財閥相關節目 |
| 9 | 小心有鬼！ | 姊弟戀 | — |
| 10 | 深切感人的韓國戲劇節目 | Netflix 最新作品 | — |

- 重新整理後只讀到 8 排（第 5 排的名稱是空白）。
- 網頁版 2 次相同的排名稱有 3 個：
  - 「`<設定檔>`，請繼續觀賞」：第 3 排，位置不變。
  - 「因為您觀賞過《薛西弗斯的神話》」：第 4 排移到第 2 排。
  - 「因為您觀賞過《離婚律師申晟瀚》」：第 7 排移到第 6 排。
- 網頁版其他 5 排的名稱不同。
- 網頁版和 omniplay 相同的排名稱：只有「`<設定檔>`，請繼續觀賞」（網頁版第 3 排，omniplay 第 2 排）。
- 結論：網頁版自己在 80 秒後重新整理，10 排中也有 5 排以上改變。

## O2 搜尋

- 關鍵字：「愛情」與「love」（M2 的 6 個中的 2 個）。
- 網頁版：點頂端列的搜尋按鈕，在 `navigation+actions+search+input` 輸入框每 350 ms 輸入 1 個字。
- 第 1 次執行時腳本沒有找到輸入框，改開 `/search?q=` 網址（每次 1 個請求，結果相同）。下表是第 2 次執行（打字）的結果。

### 1～2. `SearchPageQueryResults`

| 項目 | 結果 |
|---|---|
| `extensions.persistedQuery.id`（記值） | `2904779b-8938-46ca-90c9-94a45527e40e`（2 次執行、11 個請求都相同） |
| `extensions.persistedQuery.version`（記值） | `102` |
| 頂層的 `pageSize` | `48` |
| 頂層的 `carouselPageSize` | `18` |
| `options.pageCapabilities.base.maxTotalSections` | `24` |
| `options` 的 `maxTotalEntities`、`canHandleEntityKinds` | 有，在更深的層。O2 只記到第 5 層，沒有讀到。值見 O3 |
| `options` 的 `pageSize` | 沒有這個欄位（`pageSize` 在 `variables` 的頂層） |
| `session.id` | 有、UUID |

- `options` 的結構：

```
options
  pageCapabilities
    base
      canHandlePlayingCloudGames: boolean
      capabilitiesBySection
        pinotCarousel: { base: object }
        pinotGallery: { base: object }
        pinotList: { base: object }
      maxTotalSections: number
    canHandleComplexSectionId: boolean
    canSupportPreLaunchGames: boolean
  session
    id: string
```

- `variables` 的名稱（34 個）：`enableTheming`、`includeSearchDestinationCards`、`fetchHighResCards`、`channelsCardV2Enabled`、`loceEnabled`、`includeEntryPointSectionBackground`、`carouselPageSize`、`carouselAfterCursor`、`carouselVersion`、`pageSize`、`options`、`searchTerm`、`endCursor`、`eddEnabled`，以及 20 個 `imageParamsFor` 開頭的變數。

### 3. 打字時的請求與 `session.id`

| 搜尋 | 字數 | 請求數 | 有回應的請求 | `session.id` |
|---|---|---|---|---|
| 愛情（第 1 次） | 2 | 2 | 最後 1 個（HTTP 200） | 同一次搜尋內相同 |
| love | 4 | 4 | 最後 1 個（HTTP 200） | 同一次搜尋內相同 |
| 愛情（第 2 次，重新開頁後） | 2 | 2 | 最後 1 個（HTTP 200） | 同一次搜尋內相同 |

- 每輸入 1 個字送 1 個請求。前面的請求沒有記到回應（可能已取消）**[不確定]**。
- 3 次搜尋的 `session.id` 都相同，重新開頁後也相同（只在記憶體比較）。

### 4. 同一個詞搜尋 4 次的前 5 筆（「愛情」）

| # | 網頁版 03:04:14 | 網頁版 03:05:53（重新開頁） | omniplay 03:04 | omniplay 03:05:39 |
|---|---|---|---|---|
| 1 | 愛情怎麼翻譯？ | 愛情怎麼翻譯？ | 愛情發芽中 | 愛情發芽中 |
| 2 | 愛情發芽中 | 愛情發芽中 | 秒殺愛情 | 秒殺愛情 |
| 3 | 秒殺愛情 | 秒殺愛情 | 愛情怎麼翻譯？ | 愛情怎麼翻譯？ |
| 4 | 愛情的溫度 | 愛情的溫度 | 奔向愛情 | 奔向愛情 |
| 5 | 愛情的理解 | 愛情的理解 | 愛情的溫度 | 愛情的溫度 |

- 網頁版 2 次相同。omniplay 2 次相同。第 1 次執行（03:01～03:03）的 4 次也和上表相同。
- 網頁版和 omniplay 不同：前 5 筆的集合有 4 筆共同（「愛情的理解」只在網頁版，「奔向愛情」只在 omniplay），順序不同。omniplay 共 47 筆。
- 「love」的網頁版前 5 筆：Love、Love, Death & Robots、Temperature of Love、Can This Love Be Translated?、First Love 初戀。omniplay 沒有搜尋「love」。

## O3 `SearchPageQueryResults` 的值

- **計畫：** `docs/triage/DEF-NF-WEB-ORDER.md` 第 7.3 節，lead 決定 111 第 2 項。
- **日期：** 2026-12-17 03:09，關鍵字「愛情」。只開網頁，沒有播放。非預期進入播放頁：0 次。
- **方法：** 點頂端列的搜尋按鈕，一次輸入整個詞。送出 1 個 `SearchPageQueryResults` 請求。回應本文只在記憶體解析。
- **記錄：** `searchTerm` 改成 `<詞>`，`options.session.id` 改成 `<uuid>`。自我掃描 0 筆命中（persisted query 的 `id` 照例外）。

### 1. `variables` 全文

- persisted query：`id` `2904779b-8938-46ca-90c9-94a45527e40e`，`version` `102`（和 O2 相同）。
- 重點值：

| 變數 | 值 |
|---|---|
| `pageSize` | `48` |
| `carouselPageSize` | `18` |
| `carouselAfterCursor`、`carouselVersion`、`endCursor` | `null` |
| `loceEnabled` | `true` |
| `maxTotalSections` | `24` |

- `maxTotalEntities`：carousel 的 section 是 `150`，gallery 是 `300`，建議清單（`pinotSuggestions`）是 `100`。

```json
{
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
}
```

### 2. 回應的 section

| # | `__typename` | entity 數 | 前 3 個 entity 的 `__typename` | node 的欄位 |
|---|---|---|---|---|
| 0 | `PinotListSection` | 10 | `PinotSuggestionEntityTreatment` × 3 | `__typename`、`displayString`、`entities`、`id`、`loggingData` |
| 1 | `PinotGallerySection` | 48 | `PinotStandardBoxshotEntityTreatment` × 3 | `__typename`、`_id`、`displayString`、`entities`、`eventListeners`、`id`、`loggingData`、`sectionTreatment`、`version` |

- entity 的位置：2 個 section 都是 `node.entities.edges[].node`。

### 3. 畫面上的第 1 組結果

- 畫面由上而下：`suggestion-list-section`（建議清單，`search-suggestion-item` 10 個），再來是 `gallery`（卡片格狀排列）。
- 建議清單 10 個，等於 section 0 的 entity 數。section 0 的 `displayString` 出現在畫面上。
- 卡片的格狀區沒有標題。section 1 的 `displayString` 不在畫面文字中。
- 結論：畫面第 1 組是 section 0（建議清單，不是片子的卡片）。片子的第 1 組結果是 section 1（`PinotGallerySection`，48 個）。
