# Netflix 目錄 API（依 plugin.video.netflix 整理）

本文件是 `catalog` 模組（B1～B4）的設計依據。內容只取自參考實作的原始碼。本文件沒有對 netflix.com 送過任何請求。要用真實帳號確認的事項列在第 7 節。

## 0. 來源與標記

| 項目 | 值 |
|---|---|
| Repo | https://github.com/CastagnaIT/plugin.video.netflix（MIT） |
| Commit | `7accc24cfbf2bf798c037996119e08e6334d64cb`（2025-08-24） |
| 相關文件 | `docs/player/msl.md`（同一個 commit，MSL 協定） |

本文件只描述協定行為：端點、參數、欄位、流程。本文件沒有複製參考實作的程式碼。

引用格式是 `檔名:行號`。路徑字首省略如下：

| 簡寫 | 完整路徑 |
|---|---|
| `session/` | `resources/lib/services/nfsession/session/` |
| `dirbuilder/` | `resources/lib/services/nfsession/directorybuilder/` |
| `nfsession/` | `resources/lib/services/nfsession/` |
| `msl/` | `resources/lib/services/nfsession/msl/` |
| `playback/` | `resources/lib/services/playback/` |
| `utils/` | `resources/lib/utils/` |
| `kodi/` | `resources/lib/kodi/` |
| `common/` | `resources/lib/common/` |

標記：

- **[不確定]**：原始碼沒有直接證明，是推論。第 7 節有對應的實測項目。
- **[附加元件特有]**：只為了配合 Kodi 介面。本專案不一定要做。

專有名詞：

| 詞 | 意思 |
|---|---|
| shakti | Netflix 網站的會員 API。目錄資料走 shakti 的 `pathEvaluator` 端點 |
| Falcor | Netflix 的 JSON Graph 查詢格式。請求送「路徑」，回應是一個圖 |
| 路徑（path） | 一個 JSON 陣列，例如 `["videos",11111111,"title"]` |
| jsonGraph | shakti 回應中的圖資料 |
| LoCo | List of Components。首頁的排清單。舊名是 LoLoMo（List of Lists of Movies） |
| list id | 一排的 id，是字串。每次產生首頁時可能不同 |
| video id | 片名、季、集的數值 id |

---

## 1. 總覽

### 1.1 資料來源與分工

| 資料 | 來源 | 傳輸 |
|---|---|---|
| 首頁各排、詳細資料、季與集、海報網址、搜尋、書籤位置 | shakti `pathEvaluator`（Falcor 路徑查詢） | HTTPS 表單 POST，cookie 認證 |
| 單一片名的季與集（替代來源） | shakti `metadata` | HTTPS GET，cookie 認證 |
| 海報圖片 | Netflix 圖片 CDN 網址（在 shakti 回應中） | HTTPS GET |
| manifest、license、release | MSL（`src/msl.rs`） | MSL 加密信封 |
| 觀看進度回報 | MSL events（第 3 節） | MSL 加密信封 |

- 目錄資料不走 MSL。目錄請求只帶 cookie 與 `authURL`（`session/endpoints.py:50-55`、`session/http_requests.py:152-200`）。
- MSL 只負責播放與進度回報（`msl/msl_utils.py:29-35`）。
- 兩者共用同一組 cookie 與同一次 `/browse` 取得的值。

### 1.2 從 `/browse` 取得的值

`src/msl.rs:89-126` 的 `Site::fetch` 已經抓 `https://www.netflix.com/browse`，並解析 `netflix.reactContext`。目錄 API 要再多取下面 3 個值（`utils/website.py:43-54`）：

| 值 | reactContext 路徑（`models/` 之下） | 用途 | 現有 `Site` 有沒有 |
|---|---|---|---|
| `authURL` | `userInfo/data/authURL` | 每個 shakti 請求都要帶 | 沒有 |
| API 網址字首 | `services/data/memberapi` | shakti 端點網址 = 字首 + `/pathEvaluator` | 沒有 |
| 目前 profile guid | `userInfo/data/userGuid` | header `x-netflix.request.client.user.guid` | 沒有 |
| `BUILD_IDENTIFIER` | `serverDefs/data/BUILD_IDENTIFIER` | MSL 查詢字串的 `uiversion` | 有 |
| `esn` | `esnAccessor/data/esn` | MSL | 有 |
| `preferredLocale.id` | `geo/data/preferredLocale` | MSL `languages` | 有 |
| `membershipStatus` | `userInfo/data/membershipStatus` | 不是 `CURRENT_MEMBER` 就停止 | 有（只檢查） |
| `isAdsPlan` | `truths/data/isAdsPlan` | 廣告方案判斷 | 沒有 |

- `memberapi` 是新路徑。舊路徑 `playerModel/data/config/ui/initParams/apiUrl` 已經停用（`utils/website.py:46-47`）。
- 同一個頁面中還有 `netflix.falcorCache`。它是首頁的初始 jsonGraph。只有 `CURRENT_MEMBER` 才有（`utils/website.py:84-85`）。B1 可以不用它。
- `authURL` 和 cookie 一樣是工作階段憑證。log 不可印出 `authURL` 的值。

### 1.3 cookie 與 header

cookie 名稱（`session/cookie.py:18`）：

| 名稱 | 必要 | 說明 |
|---|---|---|
| `NetflixId` | 是 | 登入工作階段 |
| `SecureNetflixId` | 是 | 登入工作階段 |
| `nfvdid` | 否 | 裝置識別 |

本文件不記錄任何 cookie 值。現有程式從 `~/.config/nfplay/cookies.json` 讀這 3 個值（`src/msl.rs:47-55` 的 `Cookies::load`）。

shakti 請求的 header（`session/http_requests.py:158-164`）：

| Header | 值 |
|---|---|
| `User-Agent` | 和 MSL 相同（`src/msl.rs:17` 的 `UA`） |
| `Cookie` | 上面 3 個 cookie |
| `Accept` | `*/*` |
| `Content-Type` | `application/x-www-form-urlencoded` |
| `x-netflix.nq.stack` | `prod` |
| `x-netflix.request.client.user.guid` | 目前 profile guid（1.2 節） |

`/browse`、`/login`、`/SignOut` 不帶後 2 個 header（`session/http_requests.py:159-161`）。

### 1.4 shakti `pathEvaluator` 請求格式

- 方法：`POST`
- 網址：`<memberapi>/pathEvaluator`（`session/endpoints.py:50-55`、`session/http_requests.py:209-211`）
- 查詢字串（預設參數，`session/http_requests.py:171-181`）：

| 參數 | 值 | 參考實作的註解 |
|---|---|---|
| `drmSystem` | `widevine` | 使用的 DRM |
| `falcor_server` | `0.1.0` | 回應用 JSON Graph 格式 |
| `withSize` | `false` | 每個物件加 `size` 欄位 |
| `materialize` | `false` | 不存在的路徑是否回傳空值 |
| `routeAPIRequestsThroughFTL` | `false` | 沒有說明 |
| `isVolatileBillboardsEnabled` | `true` | 沒有說明 |
| `isTop10Supported` | `true` | 沒有說明 |
| `original_path` | `/shakti/mre/pathEvaluator` | 沒有說明 |

- 本文（`session/path_requests.py:24-34`、`session/http_requests.py:195-199`）：

```
path=<路徑1 JSON>&path=<路徑2 JSON>&...&authURL=<authURL>
```

- 每個路徑用不含空白的 JSON 編碼。參考實作的註解寫明 Netflix 拒絕含空白的 JSON（`session/path_requests.py:28`）。
- 路徑元素可以是字串、整數、陣列（多個鍵）或範圍物件 `{"from":0,"to":44}`（兩端都包含）。
- 回應是 JSON，要用的部分在 `jsonGraph`（`session/path_requests.py:34`）。
- 回應的 JSON 含 `"status":"error"` 時，代表 API 錯誤，訊息在 `message`（`session/http_requests.py:214-217`）。

**[不確定]** 參考實作把本文當原始字串送出，沒有 URL 編碼（`session/http_requests.py:195-199`）。Python `json.dumps` 預設把非 ASCII 字元寫成 `\uXXXX`，所以中文搜尋字也是 ASCII。Rust 版可以照樣用 `\uXXXX`，或對每個值做表單編碼。搜尋字含 `&`、`+`、`%` 時，不編碼會破壞表單。第 7 節 Q7 驗證。

### 1.5 jsonGraph 的讀法

回應中的值有 3 種包裝（`utils/api_paths.py:193-303`）：

| 形式 | 意思 | 處理 |
|---|---|---|
| `{"$type":"ref","value":["videos","11111111"]}` | 參照 | 從 jsonGraph 根依 `value` 路徑取值，可以連續參照 |
| `{"$type":"atom","value":<任何 JSON>}` | 原子值 | 取 `value`。沒有 `value` 時是空值 |
| `{"$type":"sentinel"}` | 空 | 當成沒有資料 |

- 清單用數字字串當鍵：`"0"`、`"1"`。依數字排序讀取。遇到第一個沒有 `value` 的 `atom` 或 `sentinel`，清單結束（`utils/api_paths.py:160-175`、`:319-331`）。
- 有些參照多包一層 `reference`：`{"reference":{"$type":"ref",...}}`。先拿掉外層（`utils/api_paths.py:261-266`）。
- 參照路徑第一段是 `characters` 時，參考實作略過（兒童 profile 的角色）（`utils/api_paths.py:172-174`）。

### 1.6 分頁

- 清單用範圍物件分頁。參考實作每次取 45 個（`from` 到 `from+44`）（`utils/api_paths.py:19`、`session/path_requests.py:53-84`）。
- 這次回應的項目數 < 45 時，代表沒有下一頁。否則下一頁的 `from` = 上一頁的 `from` + 45。
- 參考實作的註解：伺服器拒絕資料量太大的回應。一般清單上限是 48 個（`from` 0 到 47）（`utils/api_paths.py:15-20`）。
- 只取最少欄位時，參考實作一次取 200 個（`from` 0 到 199）（`utils/api_paths.py:20`、`dirbuilder/dir_path_requests.py:273-297`）。
- 有些清單固定只回約 40 個。`length` 欄位不代表總數（`dirbuilder/dir_path_requests.py:148-149`）。

### 1.7 錯誤處理與重新整理

| 狀況 | 參考實作的處理 | 位置 |
|---|---|---|
| 連線錯誤 | 最多試 3 次 | `session/http_requests.py:57-95` |
| 連線錯誤含 `Server disconnected`，3 次都失敗 | 視為 cookie 失效，要求重新登入 | `session/http_requests.py:79-87` |
| HTTP 404 | 重新抓 `/browse` 更新 `authURL` 與 API 網址，再試 1 次。原因是 Netflix 更新 build 後 API 網址改變 | `session/http_requests.py:98-107` |
| shakti 回 HTTP 401 | 同上，重新抓 `/browse` 後再試 1 次 | `session/http_requests.py:104-107` |
| 重新整理時 `membershipStatus` 是 `ANONYMOUS` | cookie 失效，要求重新登入 | `session/http_requests.py:124-136`、`utils/website.py:111-128` |
| HTTP 逾時 | 8 秒 | `session/http_requests.py:67`、`:74` |

- 重新整理成功後，參考實作會存回新的 cookie（`session/http_requests.py:118-119`）。現有 `src/msl.rs` 不更新 cookie 檔。**[不確定]** 伺服器輪替 cookie 後，舊值多久失效。

---

## 2. 各項功能

每節的範例都用虛構 id：

| 虛構 id | 意思 |
|---|---|
| `L-ROOT` | LoCo 根 id |
| `L-0001`、`L-0002` | list id |
| `11111111` | 電影 |
| `22222220` | 影集 |
| `22222221`、`22222222` | 第 1 季、第 2 季 |
| `22222301` | 第 1 季第 1 集 |

這些數字只是示意。它們可能和真實的 video id 重複。

### 2.1 首頁清單（LoCo 各排）

來源：`dirbuilder/dir_path_requests.py:51-67`、`utils/data_types.py:19-66`。

請求：`POST pathEvaluator`，路徑如下：

```
["loco","componentSummary"]
["loco",{"from":0,"to":50},"componentSummary"]
["loco",{"from":0,"to":50},{"from":0,"to":3},"reference",["title","summary"]]
```

- 第 3 個路徑取每排前 4 個片名。B1 要列出整排時，改用 2.1.1 節的整排請求。
- 參考實作另外對每排第 1 個片名加上圖片路徑（`dirbuilder/dir_path_requests.py:63-64`）。

回應中要用的欄位：

| jsonGraph 位置 | 內容 |
|---|---|
| `loco` | ref → `["locos","L-ROOT"]` |
| `locos.L-ROOT.componentSummary.value.length` | 排數 |
| `locos.L-ROOT."<n>"` | 第 n 排，ref → `["lists","L-0001"]`。n 從 0 開始，就是排名 |
| `lists.L-0001.componentSummary.value.displayName` | 排名稱（顯示用） |
| `lists.L-0001.componentSummary.value.context` | 排類型，例如 `continueWatching`、`queue`、`topTen`、`trendingNow`、`billboard` |
| `lists.L-0001.componentSummary.value.length` | 排中的片名數。0 代表空排 |
| `lists.L-0001."<m>".reference` | 第 m 個片名，ref → `["videos","11111111"]` |
| `videos.11111111.title.value` | 片名 |
| `videos.11111111.summary.value.type` | `movie`、`show`、`supplemental`（`common/videoid.py:84-95`） |
| `videos.11111111.summary.value.id` | video id |

處理：

- 參考實作刪掉 `context` 是 `billboard` 的排（`utils/data_types.py:25`、`:336-344`）。billboard 是首頁頂端的大型宣傳區。
- 參考實作不顯示 `length` 是 0 的排（`dirbuilder/dir_builder_items.py:378-379`）。
- `context` 對應的常見排：`continueWatching`（繼續觀看）、`queue`（我的片單）、`topTen`、`trendingNow`、`popularTitles`、`newRelease`（`resources/lib/globals.py:70-130`）。

範例回應（節錄，虛構）：

```json
{"jsonGraph":{
  "loco":{"$type":"ref","value":["locos","L-ROOT"]},
  "locos":{"L-ROOT":{
    "componentSummary":{"$type":"atom","value":{"length":2}},
    "0":{"$type":"ref","value":["lists","L-0001"]},
    "1":{"$type":"ref","value":["lists","L-0002"]}}},
  "lists":{
    "L-0001":{"componentSummary":{"$type":"atom","value":{"context":"continueWatching","displayName":"繼續觀看","length":1}},
              "0":{"reference":{"$type":"ref","value":["videos","11111111"]}}}},
  "videos":{"11111111":{"title":{"$type":"atom","value":"範例電影"},
                        "summary":{"$type":"atom","value":{"id":11111111,"type":"movie"}}}}}}
```

#### 2.1.1 整排片名

來源：`dirbuilder/dir_path_requests.py:144-159`、`utils/api_paths.py:50-57`。

```
["lists","L-0001",{"from":0,"to":44},"reference",[<欄位清單>]]
["lists","L-0001","componentSummary"]
```

- 欄位清單用 2.2 節的欄位。分頁依 1.6 節。
- list id 每次產生首頁時可能改變。參考實作用 `context` 重新找特定的排，例如 `continueWatching`（`dirbuilder/dir_path_requests.py:87-92`）。原始碼沒有證明一般分類排的 `context` 在同一個首頁中不重複。所以 B1 用 list id 指定一排，不用 `context`（6.2 節）。
- B1 不可把 list id 存到下次啟動。
- **[不確定]** 舊的 list id 失效時，回應的形式。可能是沒有 `lists.<list id>`，或是 `sentinel`。B1 把這兩種都當成失效（6.2 節）。第 7 節 Q13 驗證。

### 2.2 片名詳細資料

來源：`utils/api_paths.py:50-57`、`:98-120`、`dirbuilder/dir_path_requests.py:299-305`。

請求：

```
["videos",[11111111],[<欄位清單>]]
["videos",[11111111],["genres","cast","directors","creators","tags"],{"from":0,"to":10},["id","name"]]
```

- 第 2 段可以放多個 video id，一次查多部。

參考實作請求的欄位：`requestId`、`summary`、`title`、`synopsis`、`regularSynopsis`、`evidence`、`queue`、`inRemindMeList`、`episodeCount`、`info`、`maturity`、`runtime`、`seasonCount`、`availability`、`trackIds`、`releaseYear`、`userRating`、`numSeasonsLabel`、`bookmarkPosition`、`creditsOffset`、`dpSupplementalMessage`、`watched`、`delivery`、`sequiturEvidence`、`promoVideo`、`itemSummary`（`utils/api_paths.py:51-54`）。

詳細頁要用的欄位：

| 欄位（`videos.<id>.` 之下） | 內容 | 位置 |
|---|---|---|
| `title.value` | 片名 | `utils/api_paths.py:99` |
| `synopsis.value` | 簡介。參考實作的註解寫明 `regularSynopsis` 會回英文，所以不用它 | `utils/api_paths.py:101` |
| `releaseYear.value` | 年份 | `utils/api_paths.py:100` |
| `maturity.value.rating.value` | 分級字串 | `utils/api_paths.py:111` |
| `runtime.value` | 長度，單位秒（電影） | `utils/api_paths.py:112`、`kodi/infolabels.py:318-332` |
| `seasonCount.value` | 季數（影集） | `utils/api_paths.py:103` |
| `episodeCount.value` | 總集數（影集） | `utils/api_paths.py:106` |
| `summary.value.type` | `movie` 或 `show` | `common/videoid.py:86` |
| `bookmarkPosition.value` | 書籤位置，單位秒。沒有書籤時是 -1 | `kodi/infolabels.py:341-342`、`playback/am_video_events.py:192-193` |
| `creditsOffset.value` | 片尾字幕開始位置，單位秒 | `kodi/infolabels.py:321-332` |
| `requestId.value` | 進度回報用（第 3 節） | `playback/am_video_events.py:196` |
| `trackIds.value.trackId_jaw` | 進度回報用（電影） | `playback/am_video_events.py:202` |
| `trackIds.value.trackId_jawEpisode` | 進度回報用（單集） | `playback/am_video_events.py:200` |
| `delivery.value` | 畫質資訊（`hasHDR` 等） | `kodi/infolabels.py:220-241` |

### 2.3 季與集

#### 2.3.1 季清單

來源：`dirbuilder/dir_path_requests.py:108-123`、`utils/api_paths.py:70-73`、`utils/data_types.py:246-257`。

```
["videos",22222220,"seasonList",{"from":0,"to":44},"summary"]
["videos",22222220,"title"]
["videos",22222220,"componentSummary"]
```

| jsonGraph 位置 | 內容 |
|---|---|
| `videos.22222220.seasonList."<n>"` | ref → `["seasons","22222221"]` |
| `seasons.22222221.summary.value.id` | 季 id |
| `seasons.22222221.summary.value.shortName` | 季的短名稱，例如「第 1 季」。參考實作取其中的數字當季數（`utils/api_paths.py:104`、`:140-144`） |
| `seasons.22222221.summary.value.length` | 這一季的集數（`utils/api_paths.py:107`） |

#### 2.3.2 集清單

來源：`dirbuilder/dir_path_requests.py:125-142`、`utils/api_paths.py:75-81`、`utils/data_types.py:260-270`。

```
["seasons",22222221,"summary"]
["seasons",22222221,"componentSummary"]
["seasons",22222221,"episodes",{"from":0,"to":44},[<集欄位>]]
["videos",22222220,["title","delivery"]]
```

集欄位：`requestId`、`summary`、`synopsis`、`regularSynopsis`、`title`、`runtime`、`releaseYear`、`queue`、`info`、`maturity`、`userRating`、`bookmarkPosition`、`creditsOffset`、`watched`、`delivery`、`trackIds`、`availability`（`utils/api_paths.py:76-78`）。

| jsonGraph 位置 | 內容 |
|---|---|
| `seasons.22222221.episodes."<n>"` | ref → `["videos","22222301"]` |
| `videos.22222301.summary.value.episode` | 集數（`utils/api_paths.py:108`） |
| `videos.22222301.summary.value.season` | 季數（`utils/api_paths.py:105`） |
| `videos.22222301.title.value` | 集名 |
| `videos.22222301.runtime.value` | 長度，單位秒 |
| `videos.22222301.bookmarkPosition.value` | 書籤位置，單位秒 |

- 單集的 video id 就是 manifest 的 `viewableId`（`docs/player/msl.md` 第 11 節）。

#### 2.3.3 替代來源：`metadata` 端點

來源：`session/endpoints.py:114-118`、`nfsession/nfsession_ops.py:208-223`。

- 方法：`GET`
- 網址：`<memberapi>/metadata`
- 參數：1.4 節的預設參數，加上 `movieid=<影集 id>`、`_=<毫秒時間>`、`authURL=<authURL>`。
- 回應：`video.seasons[]`，每季有 `id`、`seq`、`episodes[]`。每集有 `id`、`seq`（`playback/am_upnext_notifier.py:155-170`、`common/misc_utils.py:24-28`）。單集另有 `runtime`、`creditsOffset`、`watchedToEndOffset`（`playback/am_playback.py:41-47`）。
- 回應是空的時候，代表這部片已經下架，或這個 profile 的語言沒有這部片（`nfsession/nfsession_ops.py:217-222`）。

一次請求就拿到整部影集。**[不確定]** 回應有沒有集名與分級。B1 先用 2.3.1 與 2.3.2 的 pathEvaluator 路徑，`metadata` 當備用。

### 2.4 海報與圖片尺寸

來源：`utils/api_paths.py:24-43`、`kodi/infolabels.py:245-263`。

在 2.1.1、2.2、2.3 節的請求中加上下面的路徑。路徑前面接 `["videos",<id>]`，或接清單項目的 `reference`：

```
["boxarts",["_665x375","_1920x1080","_342x684"],"jpg"]
["interestingMoment",["_665x375","_1920x1080"],"jpg"]
["artWorkByType","LOGO_BRANDED_HORIZONTAL","_550x124","png"]
["storyArt","_665x375","jpg"]
```

| 路徑 | 尺寸（寬 x 高） | 用途 |
|---|---|---|
| `boxarts._342x684.jpg` | 342 x 684 | 直式海報 |
| `boxarts._665x375.jpg` | 665 x 375 | 橫式小圖，適合首頁排 |
| `boxarts._1920x1080.jpg` | 1920 x 1080 | 橫式大圖 |
| `interestingMoment._665x375.jpg` | 665 x 375 | 單集截圖（集清單用） |
| `interestingMoment._1920x1080.jpg` | 1920 x 1080 | 單集截圖大圖 |
| `artWorkByType.LOGO_BRANDED_HORIZONTAL._550x124.png` | 550 x 124 | 片名標誌圖。B1～B3 不用（見下） |
| `storyArt._665x375.jpg` | 665 x 375 | 背景圖 |

- 圖片網址在 `<路徑>.value.url`（`kodi/infolabels.py:247-253`）。
- B1～B3 不請求 `artWorkByType` 路徑。Netflix 原創片的片名標誌圖可能含 Netflix 標誌，會違反 REQ-BRW-072。
- 沒有上面的圖時，參考實作改用 `itemSummary.value.boxArt.url`（`kodi/infolabels.py:254`）。
- 參考實作把圖片網址直接交給 Kodi 下載，不帶 cookie。**[不確定]** 圖片下載不要 cookie。第 7 節 Q5 驗證。
- **[不確定]** 圖片網址的有效期限。B2 的磁碟快取鍵用 video id 加尺寸，不用整個網址。
- 建議：首頁排用 `boxarts._665x375`（每張約 665 x 375 x 4 = 約 1 MiB 解碼後），詳細頁用 `boxarts._1920x1080`。

### 2.5 搜尋

2026-12-14 改寫（DEF-SEARCH，issue #81）。Netflix 已把搜尋從 Falcor 移到 GraphQL persisted query。舊的 Falcor 路徑 `search.byTerm` 回 HTTP 200，但回應中沒有搜尋資料。

來源：`CastagnaIT/plugin.video.netflix` PR #1803（2026-08～09，未合併，分支 `Breezyslasher/plugin.video.netflix` `wip`），`resources/lib/services/nfsession/directorybuilder/dir_path_requests.py` 的 `_graphql_headers`、`_search_graphql_variables`、`_search_graphql_options`、`_post_graphql`、`_req_video_list_search_graphql`。本節只依它描述協定，不複製程式碼。實作在 `src/catalog_gql.rs`。

#### 2.5.1 第 1 步：GraphQL 取片名 id

請求：`POST https://web.prod.cloud.netflix.com/graphql`，本文是 JSON。

| header | 值 |
|---|---|
| `Content-Type` | `application/json` |
| `Accept` | `*/*` |
| `Origin` | `https://www.netflix.com` |
| `Referer` | `https://www.netflix.com/browse` |
| `x-netflix.nq.stack` | `prod` |
| `x-netflix.request.client.user.guid` | `Site.profile_guid` |
| `Cookie`、`User-Agent` | 和 shakti 請求相同 |
| `X-Netflix.browserVersion`、`X-Netflix.osName`、`X-Netflix.osVersion`、`X-Netflix.uiVersion` | `Site` 的 `browser_version`、`os_name`、`os_version`、`ui_version`。值是空字串時不送 |

本文不帶 `authURL`。

| 本文欄位 | 值 |
|---|---|
| `operationName` | `SearchPageQueryResults` |
| `extensions.persistedQuery` | `{"id":"8d902979-56f2-4886-8c16-f8910f6b52ee","version":102}` |
| `variables.searchTerm` | 原字，不加 `\|`，不做 form encode |
| `variables.pageSize` | `48` |
| `variables.endCursor`、`variables.selectedSuggestionId` | `null` |
| `variables.imageParamsForStandardBoxart` | `BOXSHOT`，300 x 420，`fallbackStrategy: STILL` |
| `variables.imageParamsForCloudGameBoxart`、`imageParamsForMobileGameBoxart` | 遊戲圖片參數，342 x 192 |
| `variables.options.pageCapabilities` | 可顯示的 section 與 entity 種類（`pinotGallery`、`pinotList`，`maxTotalSections: 2`） |
| `variables.options.session.id` | 每次請求新的 UUID v4 |

回應：

| 位置 | 內容 |
|---|---|
| `data.page.sections.edges[].node.__typename` | 只讀 `PinotGallerySection`。`PinotListSection` 是建議字，略過 |
| `….entities.edges[].node.unifiedEntity.__typename` | `Movie` 或 `Show` 才收。`Game`、類型、人物略過 |
| `….entities.edges[].node.unifiedEntity.videoId` | 片名 id（數字或字串） |
| `….entities.edges[].node.displayString` | 片名。我們不用，片名取自第 2 步 |
| `errors[]` | 有任何一筆就是錯誤。只取 `extensions.code`，沒有時取 `message`，最多 80 字元 |

- id 依回應順序排列，去掉重複，最多 47 個（`SEARCH_MAX`）。
- 結果只有 1 頁，`next` 是 `None`。`from` 不是 0 時回傳空頁面，不送請求。
- persisted query id 是 Netflix 網頁版的常數，網頁版改版時可能失效。失效時回應是 `errors` 或非 200，`search` 回傳錯誤，不會變成空結果。新的 id 要從網頁版取得。

#### 2.5.2 第 2 步：Falcor 取片名與海報

id 清單不是空的時，送 1 個 shakti `pathEvaluator` 請求（1.4 節格式）：

```
["videos",["<id1>","<id2>",…],["title","summary","runtime","bookmarkPosition"]]
["videos",["<id1>","<id2>",…],"boxarts","_665x375","jpg"]
```

- 讀法和首頁排的片名相同（2.1.1 節）。結果依第 1 步的順序。
- 回應中沒有 `videos.<id>` 的 id 會略過，並印一行 `[catalog] search: <n> of <m> ids without videos entry (graph keys: <頂層鍵名>)`。只印鍵名與數量。

#### 2.5.3 錯誤處理

| 情況 | 結果 |
|---|---|
| 連線錯誤 | 重試 3 次（1.7 節），之後 `CatalogError::Network` |
| HTTP 401 或 404 | 重讀 `/browse` 1 次再送。第 2 次仍失敗：`CatalogError::Api("search: GraphQL HTTP <code>")` |
| 其他非 200 | `CatalogError::Api("search: GraphQL HTTP <code>")` |
| 200，有 `errors` | `CatalogError::Api("search: GraphQL error: <code 或 message 前 80 字元>")` |
| 200，不是 JSON 或沒有 `data.page` | `CatalogError::Parse("search: GraphQL …")` |
| 200，沒有 Movie、Show | 空頁面（沒有結果），不送第 2 步 |

- GraphQL 失敗時不改回 Falcor 的 `search.byTerm`。舊路徑回空資料，使用者會誤判成「沒有結果」。
- 錯誤訊息與 log 不含回應本文、cookie、`authURL`、profile guid。
- 參考實作把搜尋結果快取 900 秒。我們的快取鍵是（搜尋字，`from`），TTL 15 分鐘，錯誤不快取。

#### 2.5.4 舊的 Falcor 搜尋（2025-08，已失效）

依 commit `7accc24`（`dirbuilder/dir_path_requests.py:250-264`）：`["search","byTerm","|<搜尋字>","titles",47,{"from":0,"to":44},"reference",[<欄位清單>]]`，結果在 `search.byTerm."|<搜尋字>".titles.47` → `search.byReference."<結果 id>"`。2026 年起回應中沒有這些資料，不再使用。

### 2.6 繼續觀看（書籤位置）

來源：`resources/lib/globals.py:77-79`、`dirbuilder/dir_builder.py:174-184`、`nfsession/nfsession_ops.py:274-294`、`kodi/infolabels.py:318-345`。

- 「繼續觀看」是首頁中 `context` 等於 `continueWatching` 的排。用 2.1 節取得 list id，再用 2.1.1 節取整排。
- 也可以只查這一排的位置：

```
["loco",["continueWatching"],["context","id","index"]]
```

回應中 `locos.L-ROOT.continueWatching.value` 的第 3 個元素是排名，`locos.L-ROOT."<排名>".value[1]` 是 list id（`nfsession/nfsession_ops.py:283-291`）。

- 新的 profile 沒有這一排（`nfsession/nfsession_ops.py:288`）。
- 參考實作的註解：有些使用者的回應沒有 `locos`（`nfsession/nfsession_ops.py:286`）。
- 每個片名的進度：`bookmarkPosition.value ÷ runtime.value`。兩者單位都是秒。`bookmarkPosition` 是 -1 時代表沒有進度。
- 參考實作判定看完的方式：`creditsOffset` > 0 時，門檻 = `creditsOffset` − `runtime` ÷ 3000 × 50。否則門檻 = `runtime` × 90%（`kodi/infolabels.py:321-336`）。

**[不確定]** 影集在「繼續觀看」排中的項目是影集 id。參考實作沒有讀「目前看到哪一集」的欄位。影集項目的 `bookmarkPosition` 指哪一集，原始碼沒有證明。第 7 節 Q4 驗證。

### 2.7 其他端點（B1～B4 不用）

| 端點 | 用途 | 位置 |
|---|---|---|
| `/api/shakti/mre/playlistop` | 加入或移除我的片單 | `session/endpoints.py:133-138` |
| `/api/shakti/mre/viewingactivity` | 觀看紀錄。參考實作已停用 | `session/endpoints.py:140-145`、`utils/api_requests.py:302` |
| `/api/shakti/mre/profiles/switch` | 切換 profile | `session/endpoints.py:80-85` |
| `pathEvaluator` 的 `callPath` 方法 | 呼叫 `refreshListByContext` 更新一排 | `session/path_requests.py:116-141`、`nfsession/nfsession_ops.py:225-249` |

- 參考實作的註解：網站從 2023-01-15 起，停止播放後不再呼叫 `refreshListByContext`（`msl/events_handler.py:87-88`）。B4 不用它。

---

## 3. 觀看進度回報（B4）

### 3.1 端點與請求

來源：`msl/msl_utils.py:29-47`、`:223-238`、`msl/events_handler.py:67-84`、`msl/msl_request_builder.py:42-53`。

| 項目 | 值 |
|---|---|
| 端點 | `https://www.netflix.com/msl/playapi/cadmium/event/1` |
| `reqName` | `events/<事件>` |
| request data `url` | manifest 的 `links.events.href` |
| 使用者認證 | `NETFLIXID`（和 manifest 相同）（`msl/msl_requests.py:177-178`） |
| 其他 | 信封、簽章、查詢字串都和 manifest 請求相同 |

事件：

| 事件 | 意思（`msl/msl_utils.py:43-47`） |
|---|---|
| `start` | 開始播放 |
| `keepAlive` | 更新進度 |
| `engage` | 使用者操作後（暫停、跳轉、停止前）。params 多一個 `action: "User_Interaction"`（`msl/events_handler.py:196-197`） |
| `stop` | 停止播放 |
| `bind` | 用途不明。參考實作不送 |

### 3.2 時機

來源：`playback/am_video_events.py:80-147`。「tick」約 1 秒 1 次。

| 時機 | 送出的事件 | 備註 |
|---|---|---|
| 播放後第 1 個 tick | `start` | 從頭播且開始 5 秒內，`position` 送 1（不乘 1000）（`:96-98`） |
| 播放中每 60 秒 | `keepAlive` | `:103-107` |
| 暫停 | `engage` | `:113-121` |
| 恢復播放 | 不送 | `:123-125` |
| 跳轉 | `engage` | `:127-136` |
| 停止或播放結束 | `engage`，接著 `stop` | `:138-147` |
| 暫停超過 30 分鐘 | `engage`，接著 `stop`。之後停送事件，直到恢復播放。恢復後重送 `start` | `:85-90` |
| 廣告串流中 | 不送 | `:81-82` |

- 參考實作用佇列與背景執行緒送事件，佇列上限 10 筆（`msl/events_handler.py:42`）。
- 請求失敗時只寫 log，不重試，不中斷播放（`msl/events_handler.py:99-104`）。
- 參考實作的註解：伺服器不檢查格式錯誤的內容，也不回錯誤（`msl/events_handler.py:85`）。所以「沒有錯誤」不代表回報有效。

### 3.3 params 欄位

來源：`msl/events_handler.py:130-200`、`msl/msl_utils.py:85-162`。

| 欄位 | 值 | 來源 |
|---|---|---|
| `event` | 事件名稱 | |
| `xid` | 這次播放的 xid。manifest、license、release、event 用同一個 | `msl/msl_handler.py:183-184` |
| `position` | 目前位置，毫秒 | |
| `clientTime` | 現在時間，Unix 毫秒 | |
| `sessionStartTime` | 第 1 個事件的 `clientTime`。之後不變 | |
| `videoTrackId` | manifest `video_tracks[].new_track_id` | `msl/msl_utils.py:135-149` |
| `audioTrackId` | manifest `audio_tracks[].new_track_id` | `msl/msl_utils.py:116-132` |
| `timedTextTrackId` | manifest `timedtexttracks[]` 中 `isNoneTrack` 為 true 的 `new_track_id` | `msl/msl_utils.py:152-162` |
| `trackId` | 2.2 節的 `trackId_jaw`（電影）或 `trackId_jawEpisode`（單集），轉成字串 | `playback/am_video_events.py:199-202` |
| `sessionId` | `秒數 × 10000 + 1～10001 的亂數`，轉成字串。同一個播放程序固定 | `msl/events_handler.py:40` |
| `appId` | 和 `sessionId` 相同 | `msl/events_handler.py:174` |
| `playTimes` | 見下 | `msl/msl_utils.py:93-113` |
| `sessionParams` | 見下。第 1 個事件產生後不變 | `msl/events_handler.py:176-193` |

`playTimes`：

```json
{"total": <毫秒>,
 "audio": [{"downloadableId": "<音訊串流 downloadable_id>", "duration": <毫秒>}],
 "video": [{"downloadableId": "<影片串流 downloadable_id>", "duration": <毫秒>}],
 "text": []}
```

- 第 1 次的 `duration` = `position` − 1（`msl/msl_utils.py:100`）。之後 `total` 與每個 `duration` = 目前位置 × 1000（`msl/msl_utils.py:85-90`）。
- 換串流（解析度或音軌改變）時，重新計算 track id 與 `downloadableId`（`msl/msl_utils.py:74-82`）。

`sessionParams`：

| 欄位 | 值 |
|---|---|
| `isUIAutoPlay` | `false`（和 manifest 請求相同） |
| `supportsPreReleasePin` | `true` |
| `supportsWatermark` | `true` |
| `preferUnletterboxed` | `false` |
| `uiplaycontext.lolomo_id` | `"unknown"` |
| `uiplaycontext.location` | `browseTitles`（在我的片單中時是 `MyListAsGallery`） |
| `uiplaycontext.rank` | 0 |
| `uiplaycontext.row` | 0 |
| `uiplaycontext.request_id` | 2.2 節的 `requestId` |
| `uiplaycontext.track_id` | 同 `trackId`（數值） |
| `uiplaycontext.video_id` | 播放的 video id |
| `uiVersion` | `/browse` 的 `uiVersion` |

### 3.4 和現有 `src/msl.rs`、`src/netflix.rs` 的對應

B4 的交接單 Scope 必須包含 `src/msl.rs` 與 `src/netflix.rs`。

| 需要 | 現有程式 | B4 要做 |
|---|---|---|
| MSL 信封、簽章、`NETFLIXID` 認證 | `Msl::request`（私有，`src/msl.rs:269-325`） | 加公開方法 `Msl::event(&self, kind, href, params)`，內部呼叫 `request(EP_EVENTS, "events/<kind>", href, params, "")` |
| 端點常數 | 只有 `EP_MANIFEST`、`EP_LICENSE`（`src/msl.rs:18-19`） | 加 `EP_EVENTS` |
| 查詢字串 | `Msl::query`（`src/msl.rs:256-266`），已含 `reqAttempt`、`clienttype=akira`、`uiversion` | 不變 |
| request data `languages` | 用 `site.locale`（`src/msl.rs:275`） | 不變。參考實作用 profile 語言（`msl/msl_request_builder.py:49`）。**[不確定]** 兩者不同時有沒有影響 |
| xid | `negotiate`（`src/netflix.rs:131-165`）產生。只存在 `Release.xid`（`src/netflix.rs:124-128`），而 `Release` 是 `Option`（`src/netflix.rs:141`）。沒有 release href 時，xid 不會保存 | `negotiate` 另外回傳 xid，不依賴 `Release`。播放期間保留，事件也用它 |
| `links.events.href` | `negotiate` 沒有讀 | 從 manifest 讀出，和 xid 一起保存 |
| track id 與 `downloadable_id` | `pick_streams`（`src/netflix.rs:74-121`）已選出串流，但 `Prepared`（`src/netflix.rs:65-71`）沒有保存 id | `Prepared` 加上影片、音訊的 `downloadable_id` 與 `new_track_id`，以及無字幕軌的 `new_track_id` |
| `trackId`、`requestId`、書籤 | 沒有 | 播放前用 2.2 節的請求取得。參考實作用的路徑是 `["videos",[<id>],["requestId","title","runtime","queue","bookmarkPosition","watched","trackIds"]]`（`utils/api_paths.py:88-90`、`playback/am_video_events.py:205-209`） |
| 播放位置、暫停、跳轉、停止 | `engine` 模組 | `engine` 發出事件通知，B4 的回報執行緒收到後送 MSL 請求 |
| release license | 播放結束時送（`src/netflix.rs:186-191`） | **[不確定]** 先送 `stop` 再 release。參考實作兩者在不同執行緒，沒有保證順序 |
| 錯誤訊息不含敏感資料 | `src/msl.rs:52-53` 的錯誤訊息含 `NetflixId`、`SecureNetflixId` 名稱。`src/msl.rs:161` 附 HTTP 回應前 300 字。`src/msl.rs:318`、`:320`、`:322` 附 Netflix 回應內容 | 改成只含 HTTP 狀態碼與錯誤代碼。cookie 缺少時，訊息改成「cookie 檔缺少必要欄位」，不寫 cookie 名稱（REQ-BRW-070） |

- 回報必須在背景執行緒送出。MSL 請求逾時不可擋住畫面或音訊。
- 回報的 log 設計（REQ-BRW-051）：每次使用者操作寫 1 筆 log。暫停寫 1 筆（`engage`），跳轉寫 1 筆（`engage`），結束寫 1 筆。「結束」那筆含 `engage` 與 `stop` 2 個請求的結果。log 只寫操作名稱、事件名稱、位置與成功或失敗。
- 從書籤位置開始播放（REQ-BRW-023）：播放器跳轉到 `bookmarkPosition` 秒。manifest 請求不帶開始位置（`src/msl.rs:327-379` 的 `manifest` 沒有位置參數）。這時 `start` 事件的 `position` 送實際開始位置的毫秒數，不送 1。
- 現有播放器還不能跳轉：`src/player.rs:392` 的 `seek_fn` 是 `None`，`src/ui.rs:599`、`:629` 註明跳轉在 G6 才做。跳轉由 G6-SEEK 實作。B4 必須等 G6-SEEK 合併後才能做 REQ-BRW-023。

---

## 4. 風險

### 4.1 速率限制

- 參考實作沒有明確的速率限制邏輯。註解只說伺服器拒絕資料量太大的回應（`utils/api_paths.py:15-17`）。
- 每個請求最多 48 個片名，只取需要的欄位。
- 首頁開啟時，請求數控制在 3 個以內：LoCo 結構 1 個，前幾排的片名與圖片 1～2 個。
- 搜尋依 REQ-BRW-032，在使用者停止輸入 300 ms 後才送出。
- **[不確定]** 實際的速率上限。第 7 節 Q8 觀察。

### 4.2 帳號被封鎖的風險

- 本專案用網站的私有 API。Netflix 沒有公開文件，也沒有授權第三方用戶端。
- 參考實作長期公開使用，原始碼中沒有封鎖帳號的紀錄。這不代表沒有風險。
- 要降低和網頁版的差異：
  - User-Agent、`clienttype`、`uiversion` 和 `/browse` 取得的值一致。
  - 不送參考實作也不送的事件（例如 `bind`、logblob）。
  - 不大量預先抓取。只抓畫面上的排與片名。
  - 播放與進度回報用同一個 xid。
- 進度回報內容錯誤時，伺服器不回錯誤（3.2 節）。錯誤的回報可能讓「繼續觀看」顯示錯誤的位置。

### 4.3 API 版本變動

- 參考實作中有多處依日期記錄的修正，例如 API 網址路徑改變（`utils/website.py:45-47`）、MSL 端點改變（`msl/msl_utils.py:26`）、網站不再呼叫 `refreshListByContext`（`msl/events_handler.py:88`）。
- Netflix 更新 build 時，API 網址改變。處理方式是收到 HTTP 404 時重新抓 `/browse`（1.7 節）。
- 欄位缺少時，`catalog` 必須回傳空值，不可 panic。
- **[不確定]** 網頁版目前是否仍用 `pathEvaluator` 取得首頁。參考實作還在用，但網頁版可能已改用其他 API。第 7 節 Q1 驗證。如果網頁版已不用，排名與排的順序可能和網頁版不同。

### 4.4 和官方網頁版不同的行為

| 項目 | 網頁版 | 本專案（依參考實作） |
|---|---|---|
| 首頁 billboard | 有 | 刪除（2.1 節） |
| 首頁排內片名數 | 可左右無限捲動 | 一次取 45 個，捲到尾端再取下一頁 |
| 「繼續觀看」更新 | 停止播放後立刻更新 | 依進度回報。**[不確定]** 更新延遲，第 7 節 Q3 |
| 影集的「繼續觀看」 | 直接播放目前那一集 | **[不確定]** 參考實作只開季清單（2.6 節） |
| 預告片自動播放 | 有 | 不做 |
| 進度回報欄位 | 完整的追蹤資料 | 只送 3.3 節的欄位。`lolomo_id` 送 `unknown`，`row` 與 `rank` 送 0 |
| 廣告方案 | 播放廣告 | 不支援。`isAdsPlan` 為 true 時，B1 要印出警告 |

---

## 5. 可行性表

判定依本文件第 1～4 節。「有條件可行」的條件寫在括號中。有時間門檻的條目（010、020、021、030、031）都依 Q8 實測。原始碼只有逾時值，沒有一般回應時間。

| REQ-ID | 判定 | 依據與條件 |
|---|---|---|
| REQ-BRW-001 | 可行 | 本文件第 2 節涵蓋 6 項的請求格式、回應欄位與結論。結論見 REQ-BRW-002、003、010、012、020、021、030、040 |
| REQ-BRW-002 | 有條件可行（網頁版仍用 LoCo 排序，Q1、Q2） | 2.1 節取得排名與片名。排名是 `locos.<根>."<n>"` 的 n。刪掉 billboard 後再比對 |
| REQ-BRW-003 | 可行 | 2.2 節的 `title`、`releaseYear`。2.3 節的季清單與每季 `length` |
| REQ-BRW-004 | 可行 | 參考實作對連線錯誤試 3 次（1.7 節）。「重試」按鈕是 B3 的介面工作 |
| REQ-BRW-010 | 有條件可行（網頁版排序相同，Q1、Q2。回應時間，Q8） | 首頁需要 `/browse` 1 次加 shakti 1～2 次。參考實作的逾時是 8 秒，原始碼沒有一般回應時間，要實測 |
| REQ-BRW-011 | 可行 | 純介面工作，不需要目錄 API。下一頁片名用 1.6 節分頁預先抓取 |
| REQ-BRW-012 | 有條件可行（電影可行。影集要確認 `bookmarkPosition` 指哪一集，Q4） | 2.6 節：進度 = `bookmarkPosition ÷ runtime` |
| REQ-BRW-020 | 有條件可行（回應時間，Q8） | 2.2 節的 `title`、`synopsis`、`releaseYear`、`maturity` 一次請求取得。可以先用首頁已取得的欄位顯示 |
| REQ-BRW-021 | 有條件可行（回應時間，Q8） | 2.3.1 與 2.3.2 節。集數、集名、長度都有欄位 |
| REQ-BRW-022 | 可行 | 單集 id 就是 `viewableId`（2.3.2 節）。不出現 E123 依現有 release 流程（`src/netflix.rs:167-194` 的 `play`） |
| REQ-BRW-023 | 有條件可行（G6-SEEK 合併後才能做。影集要知道目前那一集，Q4。實測見 Q11） | 2.2 節的 `bookmarkPosition`。從這個位置開始播放要用 G6-SEEK 的跳轉（3.4 節）。B4 必須等 G6-SEEK 合併 |
| REQ-BRW-030 | 有條件可行（中文搜尋字的編碼方式，Q7。回應時間，Q8） | 2.5 節。前 5 個結果和網頁版相同依實測 |
| REQ-BRW-031 | 有條件可行（回應時間，Q8） | 2.5 節：沒有 `search` 鍵或清單是空的，就是沒有結果 |
| REQ-BRW-032 | 可行 | 純介面工作（300 ms 延遲送出），不需要目錄 API |
| REQ-BRW-040 | 有條件可行（圖片下載不要 cookie，Q5） | 2.4 節的圖片網址 |
| REQ-BRW-041 | 有條件可行（快取鍵用 video id 加尺寸，Q6） | 圖片網址可能改變。用 video id 加尺寸當鍵，不受網址影響 |
| REQ-BRW-042 | 可行 | 本機快取工作，不需要目錄 API |
| REQ-BRW-043 | 可行 | 本機記憶體工作。`_665x375` 解碼後約 1 MiB，64 MiB 約可放 60 張 |
| REQ-BRW-050 | 有條件可行（進度回報讓網頁版更新，Q3） | 第 3 節的 `start`、`keepAlive`、`engage`、`stop`。參考實作用同一套流程 |
| REQ-BRW-051 | 可行 | 3.2 節：暫停送 `engage`，跳轉送 `engage`，結束送 `engage` 與 `stop`。設計：每次使用者操作寫 1 筆 log，「結束」那筆含 `engage`、`stop` 2 個請求的結果（3.4 節）。所以 3 個操作對應 3 筆 log |
| REQ-BRW-052 | 可行 | 參考實作在失敗時只寫 log，不中斷播放（3.2 節）。回報在背景執行緒送出 |
| REQ-BRW-060 | 可行 | 目錄回應只留記憶體，海報依 REQ-BRW-043 上限。B2 實測 |
| REQ-BRW-061 | 可行 | 停止操作時不送目錄請求。B3 實測 |
| REQ-BRW-062 | 可行 | 播放時目錄模組不送請求。進度回報每 60 秒 1 次，負擔可以忽略 |
| REQ-BRW-070 | 有條件可行（B4 修改 `src/msl.rs` 的錯誤訊息，B4 的 Scope 包含 `src/msl.rs`） | 現有錯誤訊息違反這條：`src/msl.rs:52-53` 含 cookie 名稱，`:161`、`:318`、`:320`、`:322` 含回應內容（3.4 節）。修改後，log 只印 video id、list id 與 HTTP 狀態碼。不印 cookie 名稱與值、`authURL`、MSL 欄位、回應本文。`catalog` 從 B1 開始依同一規則 |
| REQ-BRW-071 | 可行 | 目錄回應只快取在記憶體（6.3 節）。磁碟只存圖片 |
| REQ-BRW-072 | 可行 | 介面工作。海報是內容圖片，可以顯示。B1～B3 不請求 `artWorkByType` 片名標誌圖，因為原創片的圖可能含 Netflix 標誌（2.4 節）。其他 Netflix 圖示也不下載 |

共 27 條。

---

## 6. B1 模組建議

### 6.1 檔案

- `src/catalog.rs`：目錄 API 與 jsonGraph 解析。
- `src/msl.rs`：B1 的交接單 Scope 要包含這個檔。要改 4 處：
  1. `Site`（`src/msl.rs:67-76`）加 3 個欄位：`auth_url`、`api_url`、`profile_guid`（1.2 節）。`Site::fetch`（`src/msl.rs:89-126`）已經解析 reactContext，只要多讀 3 個路徑。
  2. `Cookies::header`（`src/msl.rs:57-63`）改成公開。`catalog.rs` 組 `Cookie` header 時要用它。
  3. `Msl::handshake`（`src/msl.rs:168`）取得 `Cookies` 與 `Site` 的所有權。兩個型別（`src/msl.rs:40`、`:67`）都沒有 `Clone`。`nfview browse` 在同一個程序中同時要 `Catalog` 與 `Msl`。建議 `Cookies` 加 `Clone`，`Site` 改成共用的 `Arc<RwLock<Site>>`，交給 `Catalog` 與 `Msl`。
  4. `Catalog` 收到 404 後重新抓 `/browse`，更新 `Site`（6.2 節）。`Msl` 必須讀到同一份 `Site`，`build_identifier`（查詢字串的 `uiversion`）才會跟著更新。用第 3 項的 `Arc<RwLock<Site>>` 處理。`Msl` 內讀 `self.site` 的地方（`src/msl.rs:256-266`、`:275`、`:282`、`:327-379`、`:382-398`）改成先取讀取鎖。`Msl::site()`（`src/msl.rs:222-224`）回傳 `&Site`，改成 `RwLock` 後不能照原樣回傳。它現在沒有呼叫端，B1 刪除它。
- 新指令 `src/bin/nfview/commands/catalog.rs`：印出首頁、詳細資料、季與集、搜尋結果（REQ-BRW-002、003）。

### 6.2 公開 API 草案

```rust
pub enum Kind { Movie, Show, Season, Episode, Supplemental, Unknown }

pub struct Image { pub url: String, pub width: u32, pub height: u32 }

pub struct TitleRef {
    pub id: u64,
    pub kind: Kind,
    pub title: String,
    pub poster: Option<Image>,      // boxarts _665x375
    pub runtime_s: Option<u32>,
    pub bookmark_s: Option<u32>,    // None 代表 -1（沒有書籤）
}

pub struct Row {
    pub rank: usize,                // LoCo 中的位置，從 0 開始
    pub list_id: String,            // 只在這次工作階段有效
    pub context: String,            // continueWatching、queue、topTen...
    pub name: String,               // displayName
    pub length: usize,
    pub items: Vec<TitleRef>,       // 第 1 頁
}

pub struct Home { pub generation: u64, pub rows: Vec<Row> }  // generation 每次重新取得首頁就加 1

pub struct Details {
    pub id: u64,
    pub kind: Kind,
    pub title: String,
    pub synopsis: String,
    pub year: Option<u16>,
    pub maturity: Option<String>,
    pub runtime_s: Option<u32>,
    pub season_count: Option<u32>,
    pub episode_count: Option<u32>,
    pub bookmark_s: Option<u32>,
    pub credits_offset_s: Option<u32>,
    pub request_id: Option<String>, // 進度回報用
    pub track_id: Option<u64>,      // trackId_jaw 或 trackId_jawEpisode
    pub backdrop: Option<Image>,    // boxarts _1920x1080
}

pub struct Season { pub id: u64, pub number: u32, pub short_name: String, pub episode_count: u32 }

pub struct Episode {
    pub id: u64,                    // manifest viewableId
    pub season: u32,
    pub number: u32,
    pub title: String,
    pub runtime_s: Option<u32>,
    pub bookmark_s: Option<u32>,
    pub still: Option<Image>,       // interestingMoment _665x375
}

pub struct Page<T> { pub items: Vec<T>, pub next: Option<u32> }  // next = 下一頁的 from

pub enum CatalogError { Network, NotLoggedIn, StaleRow, Api(String), Parse(String) }

pub struct RowId { pub generation: u64, pub list_id: String }  // 從 Home 的 Row 取得

pub struct Catalog { /* cookies、Site、HTTP agent、記憶體快取 */ }

impl Catalog {
    pub fn new(cookies: Cookies, site: Arc<RwLock<Site>>) -> Self;
    pub fn home(&self, rows: usize, per_row: usize) -> Result<Home, CatalogError>;
    pub fn row(&self, id: &RowId, from: u32) -> Result<Page<TitleRef>, CatalogError>;
    pub fn details(&self, id: u64) -> Result<Details, CatalogError>;
    pub fn seasons(&self, show_id: u64) -> Result<Vec<Season>, CatalogError>;
    pub fn episodes(&self, season_id: u64, from: u32) -> Result<Page<Episode>, CatalogError>;
    pub fn search(&self, term: &str, from: u32) -> Result<Page<TitleRef>, CatalogError>;
    pub fn continue_watching(&self) -> Result<Option<Row>, CatalogError>;
    pub fn invalidate_after_play(&self, id: u64);   // 播放結束後清掉相關快取
}

// 內部
fn path_request(&self, paths: &[serde_json::Value]) -> Result<serde_json::Value, CatalogError>; // 回傳 jsonGraph
fn resolve<'a>(graph: &'a Value, v: &'a Value) -> Option<&'a Value>;  // 處理 ref、atom、sentinel
fn list_refs<'a>(graph: &'a Value, list: &'a Value) -> Vec<&'a Value>; // 依數字鍵排序，遇到空值結束
```

設計重點：

- `row` 用首頁回傳的 `RowId`（list id 加上首頁的 `generation`）指定一排，不用 `context`。原因：原始碼沒有證明一般分類排的 `context` 不重複（2.1.1 節）。
- list id 過期時重新取得首頁，規則如下：
  1. 如果 `RowId.generation` 比 `Catalog` 目前的首頁舊，`row` 回傳 `CatalogError::StaleRow`，不送請求。
  2. 如果回應沒有 `lists.<list id>`，或它是 `sentinel`，`row` 回傳 `CatalogError::StaleRow`。同時，`Catalog` 丟掉首頁快取。
  3. 首頁快取不存在，或超過 10 分鐘（6.3 節）時，下一次 `home` 重新取得首頁，`generation` 加 1。所以規則 2 之後的 `home` 一定拿到新的 list id，不會再拿到同一個失效的 id。
  4. 呼叫端收到 `StaleRow` 時，呼叫 `home` 取得新首頁。新首頁中排的順序可能改變。呼叫端用 `context` 加上 `name` 比對，找出對應的新排。用新排取代舊排，再從同一個 `from` 取資料。
  5. 如果新首頁中找不到 `context` 與 `name` 都相同的排，焦點回到第 1 排，從 `from` 0 開始。
  6. 如果新首頁的同一排再回傳 `StaleRow`，呼叫端不再重試，顯示 REQ-BRW-004 的訊息與「重試」按鈕。這條規則防止伺服器行為和預期不同時出現迴圈。
- `continue_watching` 用 `context` 等於 `continueWatching` 找排。參考實作也這樣做（2.6 節）。
- 所有函式都是同步的 blocking 呼叫（`ureq`，和 `src/msl.rs` 相同）。GUI 在背景執行緒呼叫，用 channel 收結果。
- 收到 HTTP 404 或 401 時，內部重新抓 `/browse` 更新 `Site`，再試 1 次（1.7 節）。`Site` 放在和 `Msl` 共用的 `Arc<RwLock<Site>>` 中（6.1 節）。
- 重新抓 `/browse` 最多要 8 秒（1.7 節的逾時）。抓取時不可拿著鎖。先在鎖外抓新的 `Site`，抓到後再取寫入鎖，只做替換。這樣重新整理時，播放中的 `Msl` 事件請求仍可以取讀取鎖。
- 連線錯誤試 3 次（REQ-BRW-004）。3 次都失敗時回傳 `CatalogError::Network`。
- `CatalogError` 與 log 不可含 cookie、`authURL`、回應本文。

### 6.3 快取策略

參考實作的預設 TTL：一般清單 180 分鐘，詳細資料 30 天，我的片單 60 分鐘，搜尋 15 分鐘（`resources/settings.xml:1253-1279`、`resources/lib/services/cache_management.py:92-94`、`dirbuilder/dir_path_requests.py:250-251`）。參考實作是 Kodi 目錄，每次進入目錄就重新查詢，所以 TTL 長。本專案建議用較短的 TTL：

| 資料 | 存放 | TTL | 清除時機 |
|---|---|---|---|
| 首頁結構與各排 | 記憶體 | 10 分鐘 | 播放結束後清「繼續觀看」排 |
| 詳細資料、季、集 | 記憶體 | 60 分鐘 | 播放結束後清這部片與這一集 |
| 搜尋結果 | 記憶體 | 15 分鐘 | 無 |
| 海報圖片 | 磁碟，`$XDG_CACHE_HOME/nfview/posters/` | 依 B2 | 超過 200 MiB 時刪除最久沒用的 |
| 已解碼海報 | 記憶體 | 無 | 超過 64 MiB 時釋放最久沒顯示的 |

- 目錄回應不可寫入磁碟（REQ-BRW-071）。
- 快取鍵不含 `authURL`。
- 程序結束時，記憶體快取全部丟棄。

---

## 7. 待 qa 實測清單

只由 qa 執行。同一時間只播一部片。每次播放結束後，確認 license 已釋放。「前提」欄是該項實測前必須合併的里程碑。Q1 不需要任何里程碑，由 lead 安排 qa 實測。Q1 不擋 B0 合併。

| 編號 | 前提 | 要驗證什麼 | 用哪個請求 | 預期結果 |
|---|---|---|---|---|
| Q1 | 無 | 網頁版首頁是否仍用 `pathEvaluator` | 在 Chrome 開網頁版首頁。用 DevTools「Network」分頁，以 `pathEvaluator` 篩選 | 有 `pathEvaluator` 請求，本文含 `loco` 路徑。如果沒有，記下網頁版改用的端點路徑（不記錄 cookie 與本文的值） |
| Q2 | B1 | LoCo 排序和網頁版首頁相同 | B1 指令印出首頁（2.1 節） | 刪掉 billboard 後，前 5 排的名稱與順序和網頁版相同 |
| Q3 | B4 | 進度回報讓網頁版「繼續觀看」更新 | 播放 1 集到 10:00 後停止（3.2 節的 `start`、`keepAlive`、`engage`、`stop`） | 停止後 5 分鐘內，網頁版「繼續觀看」位置和 10:00 相差小於 30 秒。記下更新延遲 |
| Q4 | B1 | 影集在「繼續觀看」中的書籤 | B1 指令印出「繼續觀看」排。對影集項目查 2.2 節的 `bookmarkPosition`、`runtime` | 記下影集項目的 `bookmarkPosition` 指哪一集。和網頁版進度條比較 |
| Q5 | B1 | 圖片下載要不要 cookie | 從 B1 輸出取 1 個 `boxarts` 網址，用 `curl -sI <網址>`（不帶 cookie）下載 | HTTP 200，`Content-Type` 是 `image/jpeg` |
| Q6 | B1 | 圖片網址是否固定 | 隔 1 天，對同一部片再查 2.4 節的 `boxarts` 網址 | 記下網址是否相同 |
| Q7 | B1 | 中文與特殊字元搜尋 | B1 指令搜尋 3 個中文詞，再搜尋 `a&b`、`a+b`、`100%`（2.5 節） | 中文詞有結果，前 5 個和網頁版相同。`a&b`、`a+b`、`100%` 都不出現 HTTP 錯誤 |
| Q8 | B1 | 回應時間與速率 | B1 指令連續查首頁 5 次，每次間隔 10 秒。再查 5 部片的詳細資料、1 部影集 3 季的集清單、6 個搜尋字。每次印出耗時 | 首頁（`/browse` 加首頁 shakti 請求）每次總時間 < 5 秒（REQ-BRW-010）。詳細資料每次 < 2 秒（REQ-BRW-020）。季的集清單每次 < 2 秒（REQ-BRW-021）。搜尋每次 < 3 秒（REQ-BRW-030、031）。不出現 HTTP 429 或 403 |
| Q9 | B4 | 回報失敗不影響播放 | 播放中中斷網路 5 秒再恢復 | log 有回報失敗紀錄，播放繼續 |
| Q10 | B1 | `profile_guid` header 的作用 | B1 指令印出首頁，比對網頁版目前 profile 的首頁 | 兩者相同 |
| Q11 | G6-SEEK、B4 | 從書籤位置開始播放（REQ-BRW-023） | 播放 1 部電影到 10:00 後結束。從「繼續觀看」再開啟（2.6 節的 `bookmarkPosition`，3.4 節的跳轉） | 開始時間和書籤位置相差小於 30 秒。Q4 確認影集書籤指哪一集後，再用 1 集測同樣的步驟（REQ-BRW-023 的驗收用 1 集），預期結果相同 |
| Q12 | B1 | B1～B3 沒有請求片名標誌圖（REQ-BRW-072） | 不需要請求。檢查 B1～B3 的程式與 log | 沒有 `artWorkByType` 請求。顯示的圖片只有 `boxarts` 與 `interestingMoment` |
| Q13 | B1 | 舊 list id 失效時的回應形式 | B1 指令印出首頁，記下 1 個 list id。15 分鐘後重新取得首頁，再用舊 list id 查 2.1.1 節的整排請求 | 記下回應：沒有 `lists.<list id>`、`sentinel`，或仍有資料。B1 依結果確認 `StaleRow` 的判斷 |
