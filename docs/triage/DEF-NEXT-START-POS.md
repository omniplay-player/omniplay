# DEF-NEXT-START-POS：換到下一集時的開始位置

lead 交接單 `wt/lead-build/triage-next-start-pos.md`。triage，2026-12-17。只查程式、公開資料與現有文件。沒有播放，沒有送 Netflix 的請求。

## 1. 結論（定案見第 6 節：從下一集的 `seamlessStartMillis` 開始）

- 來源不能只靠程式確定。要用帳號觀察 1 次（第 5 節），排進下一次 Netflix 觀察。
- 「下一集本來就有觀看進度」的可能性較高（第 3 節）。理由：
  - UX-OBS-2 的影集是「繼續觀看」第 1 張，使用者正在看這部影集，下一集可能有進度。
  - R-UXDATA 自動換集時，第 2 集從開頭播放，並在第 5.9 秒出現「略過介紹」按鈕。網頁版沒有自動跳過片頭。
- omniplay 現在的換集也用 bookmark（第 4 節）。如果觀察證實是 bookmark，omniplay 的規則已經相同，只要確認 bookmark 是最新的。
- 片頭與前情提要的位置有資料來源（第 2 節）。如果觀察證實網頁版跳過片頭或前情提要，可以用這些欄位修正。

## 2. 片頭、前情提要、片尾的欄位

| 欄位 | 意思 | 來源 | omniplay 有沒有讀 |
|---|---|---|---|
| Falcor `videos.<id>.creditsOffset`（秒） | 片尾名單開始的位置 | `src/catalog.rs` 34、614 行 | 有。`credits_offset_s`，用在倒數與「看完」的判斷 |
| Falcor `videos.<id>.bookmarkPosition`（秒） | 觀看進度。沒有時是 -1 | `src/catalog.rs` 34 行 | 有。`bookmark_s` |
| `metadata` 端點的 `skipMarkers.credit.start`、`.end`（毫秒） | **片頭**（opening credits）。Kodi 外掛的按鈕文字是「Skip intro」 | `plugin.video.netflix` 的 `services/playback/markers.py` 39 到 52 行，字串 30076 | 沒有。`docs/catalog/api.md` 2.3.3 節列為備用來源 |
| `metadata` 端點的 `skipMarkers.recap.start`、`.end`（毫秒） | 前情提要。按鈕文字「Skip recap」 | 同上，字串 30077 | 沒有 |
| `metadata` 端點的 `watchedToEndOffset` | 「看完」的位置 | `services/playback/am_playback.py` 41 到 47 行 | 沒有 |
| 網頁 GraphQL `PlayerMetadataData` 的 `startCreditOffsetMs`、`endCreditOffsetMs` | 依 Netflix 的命名，`credit` 是片頭 | R-UXDATA B1 節。數值沒有記錄 | 沒有 |
| 網頁 GraphQL `PlayerMetadataData` 的 `startRecapOffsetMs`、`endRecapOffsetMs` | 前情提要 | 同上 | 沒有 |
| Falcor `videos.<id>.postplay` 的 `seamlessStart`、`seamlessStartMillis`、`seamlessEnd`、`seamlessEndMillis` | 換集時銜接的位置 | R-UXDATA B2 節。數值沒有記錄 | 沒有 |

修正 R-UXDATA B1 節的判讀：

- 該節寫「`PlayerMetadataData` 只有前情提要與片尾名單的位置，沒有片頭」。
- Netflix 的 `credit` 指片頭的工作人員名單。Kodi 外掛用 `skipMarkers.credit` 做「略過介紹」。片尾的位置另用 `creditsOffset` 與 `logicalEndOffsetSec`。
- 所以 `startCreditOffsetMs`、`endCreditOffsetMs` 很可能就是片頭的位置。**[不確定]** 要用第 5 節的數值確認。

## 3. 2 次網頁版觀察的比較

| 項目 | R-UXDATA（2026-12-15） | UX-OBS-2 |
|---|---|---|
| 怎麼換集 | 倒數結束，自動播放第 2 集 | 倒數結束，自動播放下一集 |
| 下一集的開始位置 | 開頭。第 5.9 秒有「略過介紹」按鈕 | 第 32 秒 |
| 下一集有沒有進度 | 沒有記錄 | 沒有記錄。影集是「繼續觀看」第 1 張 |
| 片頭的位置 | 沒有記錄 | 沒有記錄 |

- R-UXDATA 的「略過介紹」按鈕在第 5.9 秒仍然顯示，表示網頁版沒有跳過片頭。2 次的換集方式相同，所以 UX-OBS-2 的 32 秒不太可能是「自動跳過片頭」。
- 32 秒仍可能是「自動跳過前情提要」或 `seamlessStart`。這 2 個沒有資料可以排除。
- 網頁 UI 的換集程式（不在 cadmium 播放器核心中）沒有取得。cadmium 6.0055 中的 `autoSkip` 只用在廣告（位移 1194058、1506039）。

## 4. omniplay 現在的做法

- 換集：`play_next`（`src/browse.rs`）照「在詳細頁選這一集」播放。開始位置由 `play_title`（`src/browse.rs` 2271 到 2283 行）決定。
- 規則：`playreport::start_position_s`（`src/playreport.rs` 85 行）。有 bookmark 時從 bookmark 開始。已經「看完」（依 `creditsOffset` 與片長）時從 0 開始。沒有 bookmark 時從 0 開始。
- bookmark 取自詳細頁開啟時讀的集清單。播放期間不重新讀，所以下一集的 bookmark 可能是詳細頁開啟時的值。

## 5. 要用帳號觀察的項目（排進下一次 Netflix 觀察，不另發租約）

用 1 部影集的連續 2 集（第 N 集、第 N+1 集）。第 N+1 集最好沒有觀看進度，這樣結果最好判讀。

觀察前（omniplay，不播放）：

1. `omniplay catalog episodes <季 id>`：記錄第 N+1 集的 `bookmark`。

網頁版（記數值。這些是內容的時間位置，不是帳號資料）：

1. 第 N 集播放時：`PlayerMetadataData` 的 `startRecapOffsetMs`、`endRecapOffsetMs`、`startCreditOffsetMs`、`endCreditOffsetMs`、`logicalEndOffsetSec`。
2. 第 N 集：Falcor `postplay` 的 `seamlessStart`、`seamlessStartMillis`、`seamlessEnd`、`seamlessEndMillis`、`seamlessCountdownSeconds`。也記錄 `postplay` 中其他名稱含 `seamless` 或 `start` 的欄位名稱。
3. 第 N 集：倒數按鈕出現時的 `currentTime`。
4. 自動換到第 N+1 集後：第 1 次讀到的 `currentTime`，與第 N+1 集的 `PlayerMetadataData` 的 4 個 `*OffsetMs`。
5. 第 N+1 集：「略過介紹」與「略過前情提要」按鈕出現與消失的 `currentTime`。

判讀（triage 收到後做）：

| 第 N+1 集的開始位置 | 判斷 | omniplay 要改的地方 |
|---|---|---|
| 等於觀察前的 bookmark | 下一集的觀看進度 | 規則已經相同。換集前重新讀下一集的 bookmark |
| 等於 `endRecapOffsetMs` | 自動跳過前情提要 | 讀前情提要的位置（`metadata` 的 `skipMarkers.recap`，或 GraphQL），換集時從這裡開始 |
| 等於 `endCreditOffsetMs` | 自動跳過片頭 | 讀片頭的位置，換集時從這裡開始 |
| 等於 `seamlessStart` | 銜接位置 | 讀 `postplay` 的銜接資料 |
| 都不相等 | 不能判斷 | triage 再查 |

同一次觀察順便記錄的倒數比較：倒數出現的位置（第 3 項）和 `creditsOffset`、`logicalEndOffsetSec` 的差（REQ-UX-031，pm 的登錄）。

## 6. 觀察結果的判讀（2026-12-17）

來源：`docs/qa/DEF-NEXT-START-POS.md`（qa，併在 G6-SEEK-NFLOW 的租約中）。

### 6.1 定案

依第 5 節的判讀表：

| 第 N+1 集的開始位置 | 比較 | 結果 |
|---|---|---|
| 6.246 秒 | 觀察前的 bookmark：沒有 | 不相等 |
| 6.246 秒 | `endRecapOffsetMs`、`endCreditOffsetMs`：都是 0 | 不相等 |
| 6.246 秒 | 第 6 集的 `seamlessStartMillis`：5922 | **相等**（差 0.324 秒，在 0.5 秒的讀取間隔內） |

- **定案：網頁版自動換集時，從下一集的銜接位置（`seamlessStartMillis`）開始。** 不是觀看進度，也不是自動跳過片頭或前情提要。
- 這個值在 2 個地方都有，而且相同：
  - 第 N 集的 `postplay.value[0].items[0].actions[0].seamlessStartMillis`（下一集的 id 在同一個項目中）。
  - 第 N+1 集自己的 `postplay.value[0].currentEpisodeSeamlessData.seamlessStartMillis`。
- UX-OBS-2 的「第 32 秒」很可能也是那一集的 `seamlessStart`。R-UXDATA 從 0 秒開始，很可能是那一集的 `seamlessStart` 為 0。**[不確定]** 這 2 次沒有記錄數值。
- omniplay 現在換集時用 `start_position_s`：沒有 bookmark 時從 0 開始。所以和網頁版差了 `seamlessStart` 秒（這次 5.9 秒）。

### 6.2 其他發現（不在本修正範圍）

- **倒數的位置：** 網頁版在 3655.209 秒出現倒數。這和 `seamlessEndMillis`（3653.900 秒）差 1.3 秒，和 `logicalEndOffsetSec`（3653）差 2.2 秒，都在讀取間隔與按鈕動畫的誤差內。omniplay 用 `creditsOffset`，這次沒有讀到。所以 REQ-UX-031（倒數的位置）可以改用同一個 `postplay` 的 `currentEpisodeSeamlessData.seamlessEndMillis`。交 pm 與 lead 決定是否另開任務。
- **倒數長度：** 約 5 秒，等於 `seamlessCountdownSeconds`（5）。
- **片頭與前情提要：** 這部影集 4 個 `*OffsetMs` 都是 0，沒有「略過」按鈕。第 2 節的 `credit` 是否就是片頭，這次不能確認。

### 6.3 修正交接單：DEF-NEXT-START-POS

**Background:** 6.1 節。網頁版自動換集從下一集的 `seamlessStartMillis` 開始，omniplay 從 0 開始。

**Scope:** `src/catalog.rs`（`postplay` 的請求與解析）、`src/browse.rs`（換集時的開始位置）、`src/playreport.rs`（開始位置的規則與測試）、`docs/catalog/api.md`（新增 `postplay` 一節）。要改 `src/player_next.rs` 時，先向 lead 說明。

**Steps:**

1. `Catalog` 加 `postplay(video_id)`：Falcor `["videos", <id>, "postplay"]`。只讀下面 3 個值，其他欄位不存：
   - `value[0].items[0]` 的下一集 id（`videoId`，**[不確定]** 欄位名稱，照 qa 原始資料或網頁版的回應確認）。
   - `value[0].items[0].actions[0].seamlessStartMillis`。
   - `value[0].currentEpisodeSeamlessData.seamlessEndMillis`（給 6.2 節的後續任務，現在只存不用）。
   - 沒有 `postplay`、格式不同、請求失敗：回傳 None，記 1 行 `postplay: none (<原因>)`。不影響播放。
2. 第 N 集播放中，在倒數開始前預先讀第 N 集的 `postplay`（例如播放開始後，或倒數前 60 秒）。用背景工作，不讓畫面等待。
3. 換集的開始位置（`play_next` 的 `NextPick::Episode` 與下一季第 1 集）：
   - 下一集有有效的 bookmark（`start_position_s` 不是 0）：照舊從 bookmark 開始。**[不確定]** 網頁版在有 bookmark 時的規則沒有觀察。
   - 沒有 bookmark，或已經看完：`postplay` 的下一集 id 等於要播的集，而且 `seamlessStartMillis` 大於 0 時，從這個位置開始。
   - 其他情況：從 0 開始（現在的行為）。
4. 開始位置的精度：`playreport::Title::start_s` 是整數秒。毫秒無條件進位成秒（5922 → 6），不往前取，以免播出銜接點前的畫面。改成毫秒的成本小時，可以改用毫秒。
5. 使用者在詳細頁自己選集時，不用 `seamlessStart`（網頁版的這個情況沒有觀察）。
6. log 1 行：`play next start=<秒> source=bookmark|seamless|zero seamless_ms=<值或 ->`。`seamless_ms` 是內容的時間位置，不是帳號資料。
7. `docs/catalog/api.md` 新增 `postplay` 的欄位說明，來源寫 `docs/qa/DEF-NEXT-START-POS.md`。

**Acceptance Criteria:**

1. `cargo test`：開始位置的規則。
   - bookmark 有效時用 bookmark。
   - 沒有 bookmark、`postplay` 下一集 id 相符、`seamlessStartMillis` 5922：開始位置 6 秒。
   - id 不相符、值是 0、沒有 `postplay`：0 秒。
   - 詳細頁自己選集：不用 `seamlessStart`。
2. `cargo test`：`postplay` 的解析用假回應，含 qa 記錄的結構（`items[0].actions[0]`、`currentEpisodeSeamlessData`）。缺欄位時回傳 None，不 panic。
3. `--fake` 的換集流程不變（假資料沒有 `postplay` 時從 0 開始）。
4. qa 帳號實測，需要 Netflix 租約，可以和下一次 Netflix 實測一起做。用 qa 這次的影集（第 1 季）：
   - 從詳細頁播放第 6 集，跳到最後 5 分鐘，等倒數結束自動換到第 7 集。
   - 第 7 集沒有 bookmark 時，檢查下面 3 項：
     - log 有 `play next start=<秒> source=seamless`。
     - `start` 等於同一行 `seamless_ms` 進位後的秒數，而且大於 0。
     - 第 7 集的第 1 個畫面時間和 `start` 相差不到 1 秒。
   - 不用網頁版比對。這次的觀察已經證實網頁版用同一個欄位（6.1 節）。

**一行試播：**

```
cargo test --release --lib playreport
```

## 7. 驗收 5 FAIL 的判讀（2026-12-17）

lead 交接單 `wt/lead-build/triage-postplay-none.md`。來源：`docs/qa/DEF-NEXT-START-POS.md` 第 6、7 節。

### 7.1 結論

- **服務對 omniplay 的請求不回 `postplay`。** 回應是 HTTP 200，但 `jsonGraph` 是空的。omniplay 的解析沒有錯。
- 同一個請求加上 `["videos",<id>,["title","runtime"]]` 時，這 2 個值有回來。所以 `videos.<id>` 這一層正常，只有 `postplay` 沒有回。
- `materialize=true` 也是空的。
- 網址的路徑和網頁版相同（`.../memberapi/release/pathEvaluator`）。差異只可能在查詢參數、本文的格式或 header。網頁版的這 3 項沒有記錄，所以要先觀察（7.4 節），再寫修正交接單。
- 可能性最高的是 header。DEF-NF-WEB-ORDER-SEARCH 的根因也是 header：補上網頁版的 `x-netflix.context.*` 等 header 後，結果才和網頁版相同（`docs/triage/DEF-NF-WEB-ORDER.md` 第 12 節）。**[不確定]**

### 7.2 實測（triage，Netflix 租約，只送目錄請求）

- 執行檔：`8c3d08f` 加 1 個診斷用子指令，只在 scratchpad 編譯，沒有 commit。請求的網址、header、本文和 `Catalog::path_request` 相同。
- 只印 key 名稱與 JSON 型別，不印值。id 是第 6 集 81697780（qa 實測同一集）。
- 3 個請求，沒有播放，沒有申請 license。用完歸還租約。

| 請求 | path | 查詢參數 | HTTP | 本文長度 | `jsonGraph` |
|---|---|---|---|---|---|
| A | `["videos",<id>,"postplay"]` | 現在的 `QUERY` | 200 | 57 bytes | 空的 |
| B | A 加 `["videos",<id>,["title","runtime"]]` | 現在的 `QUERY` | 200 | 185 bytes | `videos.<id>` 只有 `title`、`runtime`（都是 `atom`） |
| C | 同 A | `materialize=true`，其他相同 | 200 | 57 bytes | 空的 |

- 回應頂層 3 次都是 `jsonGraph`（object）與 `paths`（array）。沒有 `status: error`。
- 沒有 `$type: "atom"` 而沒有 `value` 的情況，也沒有回到別的位置。服務直接略過這個 path。
- 所以 `parse_postplay` 回傳 `no postplay` 是正確的結果。`tests/fixtures/postplay/episode.json` 的結構不是原因。

### 7.3 和網頁版的差異

| 項目 | omniplay | 網頁版 |
|---|---|---|
| 網址路徑 | `<memberapi>/pathEvaluator`，`memberapi` 以 `release` 結尾 | `/nq/website/memberapi/release/pathEvaluator`（`docs/qa/R-UXDATA-obs.md` B1） |
| path | `["videos",<id>,"postplay"]` | 相同（qa 的紀錄） |
| 查詢參數 | `docs/catalog/api.md` 1.4 節的 8 個 | 沒有記錄 |
| 本文 | `path=<JSON>&authURL=<值>` | 沒有記錄 |
| header | `docs/catalog/api.md` 1.3 節的 6 個 | 沒有記錄 |
| 方法 | POST | 沒有記錄 |
| 時間 | 播放器開啟後 | 開始播放後 2.7 秒（B1） |

- 時間的差異不太可能是原因。網頁版在第 5 集片尾前讀到第 5 集的 `postplay`，在開播後 2.7 秒也讀過。omniplay 在第 6 集播放中讀，也沒有回。**[不確定]** 這次的診斷沒有在播放中送出，所以「服務只在播放中回 `postplay`」還不能排除。7.4 節第 5 項用來判斷。

### 7.4 觀察 O-PP（qa，網頁版，下一次 Netflix 觀察時做）

只記名稱與網頁 App 的常數。不記 cookie、`authURL` 的值、設定檔 id。自我掃描照 R-UXNAV。

1. 網頁版開始播放 1 集影集。找 path 含 `postplay` 的 `pathEvaluator` 請求。
2. 記錄：
   1. 方法（GET 或 POST）。
   2. 查詢參數的名稱與值。`authURL` 只記名稱。
   3. 本文參數的名稱。`path` 記完整的值，把 id 換成 `<id>`。同一個本文有其他 path 時，也照樣記。
   4. header 名稱全部（`requestWillBeSent` 與 `requestWillBeSentExtraInfo`）。`x-netflix.*` 記值。`x-netflix.request.id` 等每次不同的值只記格式。`cookie` 不記值。
3. 回應 `jsonGraph.videos.<id>` 下面的 key 名稱。
4. 同一頁開著，不播放（例如停在詳細頁）時，網頁版有沒有送 `postplay` 的請求。
5. 選做：在**沒有播放**的頁面重送 1 次 `postplay`。用 DevTools 主控台，網址、header、本文照第 2 項。記錄 `jsonGraph` 是否有 `postplay`。有：原因是請求的差異。沒有：服務只在播放中回。

### 7.5 修正方向（O-PP 之後寫交接單）

- 原因是 header 或查詢參數時：`Catalog::postplay` 用網頁版的值送出。產生 header 時，可以共用 DEF-NF-WEB-ORDER-SEARCH 改好的 `catalog_gql::headers`（11.1 節的值）。Scope：`src/catalog.rs`、`docs/catalog/api.md`。
- 原因是服務只在播放中回時：把 `prefetch_postplay` 移到 license 取得之後。**[不確定]** 這需要 O-PP 第 5 項的結果。
- 不影響其他目錄請求。首頁、詳細頁、集清單的 `pathEvaluator` 請求現在都有回應。
- 第 6.3 節的 Steps 第 3 到 7 步與 Acceptance Criteria 不變。現在的實作在 `postplay` 有回應時已經可以用（單元測試）。

## 8. O-PP 的判讀與修正交接單（2026-12-17）

來源：`docs/qa/DEF-NEXT-START-POS.md` 第 8 節（qa `c25adfe`）。

### 8.1 結論

- **根因：** 網頁版用 Falcor **call** 讀 `postplay`：查詢參數 `method=call`，本文 `callPath=<路徑>`，加 3 個 `param`。omniplay 用 Falcor **get**（本文 `path=<路徑>`）。服務對 get 不回 `postplay`（7.2 節：HTTP 200，`jsonGraph` 是空的）。
- 播放狀態不是原因：網頁版在 `/browse` 重送同一個請求，也有 `postplay`（qa 8.4 節）。所以 `prefetch_postplay` 的時間不用改。
- 回應的位置和 get 相同：`jsonGraph.videos.<id>.postplay`，`atom`，`value[0]`（qa 8.2 節）。現在的 `parse_postplay` 可以照用。
- **[不確定]**
  - 3 個 `param` 的值沒有記錄。修正前要先補記（8.3 節）。
  - header 的影響沒有分開測（qa 8.4 節）。修正先只改成 call，header 不改（8.4 節第 5 步）。

### 8.2 call 請求的格式

參考實作 `plugin.video.netflix` 的 `callpath_request`（`session/path_requests.py` 116～141 行）和 qa 8.1 節的紀錄相同：

```
POST <memberapi>/pathEvaluator?<查詢參數>&method=call
本文：callPath=<路徑 JSON>&param=<參數 1 JSON>&param=<參數 2 JSON>&param=<參數 3 JSON>&authURL=<authURL>
```

- JSON 不含空白。參考實作的註解：數字、字串、空白的格式不對時，服務回 HTTP 401。
- 查詢參數用 qa 8.1 節網頁版的值：`webp=true`、`drmSystem=widevine`、`isVolatileBillboardsEnabled=true`、`isTop10Supported=true`、`hasVideoMerchInBob=true`、`hasVideoMerchInJaw=true`、`falcor_server=0.1.0`、`withSize=true`、`materialize=true`、`original_path=/shakti/mre/pathEvaluator`，加 `method=call`。
- `withSize=true`、`materialize=true` 只用在這個請求。其他 get 請求的 `QUERY` 不改。

### 8.3 補記 O-PP2（qa，網頁版，幾分鐘，下一次 Netflix 觀察時做）

- 開始播放 1 集影集。在 `postplay` 的 call 請求中，記錄 3 個 `param`。
- 每個 `param` 記：JSON 型別。字串與數字記值，但下面 2 種只記格式：
  - 和片子 id、`trackId` 相同的值：記「等於片子 id」或「數字，N 位」。
  - 帳號、設定檔、裝置的識別碼（例如 ESN、guid）：只記格式。
- 物件只記 key 名稱與每個 key 的型別。值是常數（例如 `true`、`"foreground"`）時，記值。
- 記錄前照 qa 8.5 節的規則掃描 ESN 與帳號識別碼的格式。
- 不播放也可以：在 `/browse` 開著，用 qa 8.4 節的方法讀已經記錄過的請求。**[不確定]** 網頁版不播放時不送 `postplay`（qa 8.3 節），所以還是要開播 1 次。

### 8.4 修正交接單：DEF-NEXT-START-POS Redo

**Background:** 第 7 節與 8.1 節。omniplay 用 Falcor get 讀 `postplay`，服務不回。網頁版用 Falcor call。

**相依：** 8.3 節 O-PP2 的 3 個 `param`。lead 可以先派工，swe 先寫第 1～4 步。O-PP2 完成後再填 `param` 的值。

**Scope:** `src/catalog.rs`（`postplay`、新的 call 請求函式、測試）、`docs/catalog/api.md`（2.9 節、1.4 節、2.7 節的 `callPath` 列）。

**Steps:**

1. `Catalog` 新增 1 個 call 請求函式（例如 `call_request(what, call_path, params)`）。
   - 網址與查詢參數照 8.2 節。
   - 本文：`callPath=`、每個參數 1 個 `param=`、`authURL=`。每個值是不含空白的 JSON，再用 `form_encode`。
   - header、重試、HTTP 401／404 時重新讀 `/browse` 的處理，和 `path_request` 相同。可以把共用的部分抽成 1 個函式。
   - 回應用 `parse_graph` 取 `jsonGraph`。
2. `Catalog::postplay` 改用第 1 步的函式：`call_path` 是 `["videos",<id>,"postplay"]`，`params` 是 O-PP2 的 3 個值。
   - 值要用片子 id 或 `trackId` 時，`Source::postplay` 的參數照需要增加。改 `src/browse.rs` 的呼叫時，先向 lead 說明 Scope。
3. `parse_postplay` 不改。
4. log 不改：成功時 `postplay id=<id>: next=<id> seamless_ms=<值>`，失敗時 `postplay: none (<原因>)`。不印本文與 `param` 的值。
5. header 不改。qa 實測仍是 `postplay: none (no postplay)` 時，triage 再判讀 header（qa 8.1 節的表）。
6. `docs/catalog/api.md`：
   - 2.9 節改成 call 的格式（8.2 節），來源寫 `docs/qa/DEF-NEXT-START-POS.md` 第 8 節。
   - 1.4 節加 1 段：get 與 call 的差別。
   - 2.7 節 `callPath` 那一列加上 `postplay`。

**Acceptance Criteria:**

1. `cargo test`：
   - call 請求的網址有 `method=call`、`withSize=true`、`materialize=true`。其他 get 請求的網址不變（現有測試）。
   - 本文等於 `callPath=<編碼後的路徑>&param=...&param=...&param=...&authURL=...`，JSON 不含空白，`param` 依順序。
   - `postplay` 的假回應照舊解析（現有的 `postplay_parse`、`postplay_shapes`、`postplay_missing_fields`）。
   - 請求失敗、HTTP 401 後重新讀 `/browse` 的處理和 get 相同。
2. `--fake` 的換集流程不變。
3. qa 帳號實測（Netflix 租約）：照 6.3 節的驗收 4。lead 指示：從第 8 集最後 5 分鐘開始，等倒數結束自動換到第 9 集（qa 8.5 節）。
   - 第 8 集開播後，log 有 `postplay id=<第 8 集>: next=<第 9 集> seamless_ms=5922`。
   - 換集時有 `play next start=6 source=seamless seamless_ms=5922`。
   - 第 9 集的第 1 個畫面時間和 6 秒相差不到 1 秒。

**一行試播：**

```
cargo test --release --lib catalog::tests::postplay
```

### 8.5 O-PP2 的結果（2026-12-17）

來源：`docs/qa/DEF-NEXT-START-POS.md` 第 9 節。

- 3 個 `param` 依序是 `"webp"`、`false`、`false`。都是 JSON 常數，沒有識別碼。
- 8.4 節交接單照下面的修改派工：
  - **相依：** 刪除。O-PP2 已完成。
  - **Steps 第 2 步：** `params` 是常數 `["webp", false, false]`，依這個順序送出。不用片子 id 或 `trackId`，`Source::postplay` 與 `src/browse.rs` 不改。
  - **Acceptance Criteria 第 1 項：** 本文等於 `callPath=["videos",<id>,"postplay"]&param="webp"&param=false&param=false&authURL=<值>`（各值再經 `form_encode`）。測試用固定的 id 比對整個字串。
- 其他步驟不變。
