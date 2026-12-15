# R-UXDATA 研究：UX-FLOW 的資料來源

- issue：#138。需求：`docs/requirements/ux-flow.md`。lead 決定 73、74（`handoff/KICKOFF-lead.md`）。
- 範圍：lead 在 issue #138 留言的 6 點。本文件只寫資料來源，不改程式碼。
- 本研究沒有對服務送請求，沒有播放，沒有開瀏覽器。

## 來源與用詞

| 代號 | 意思 |
|---|---|
| obs | qa 觀察紀錄 `docs/qa/R-UXDATA-obs.md`（e3b8aac）。行號是這個檔的行號 |
| 程式碼 | 本分支的 omniplay 程式碼，基底 c52bb88。行號是這個 commit 的行號 |
| 附加元件 | 開源專案 https://github.com/CastagnaIT/plugin.video.netflix ，commit 7accc24（2025-08-24）。路徑省略 `resources/lib/` |
| Falcor 請求 | omniplay 送到 memberapi `pathEvaluator` 的請求（`src/catalog.rs:721-755`） |
| GraphQL 請求 | POST `/graphql`，本文用 persisted query 的 id 與版本（`src/catalog_gql.rs:99-115`） |
| 片頭 | 服務資料中的 intro 區段 |
| 前情提要 | 服務資料中的 recap 區段 |
| 片尾位置 | 片尾名單開始的時間（credits） |

## 總表

| # | 項目 | 結論 | 每次動作新增的請求 |
|---|---|---|---|
| 1 | 片頭與片尾的位置 | 有條件可行 | 片尾 0 個。前情提要 1 個。片頭待 qa 確認 |
| 2 | 下一集與片尾推薦 | 下一集可行。電影推薦有條件可行 | 0 或 1 個 |
| 3 | 演員、類型、類似內容 | 有條件可行 | 開詳細頁時 2 個 |
| 4 | 主打區 | 可行 | 0 個 |
| 5 | 我的清單 | 讀取可行。寫入等 lead 決定 | 讀取 0 個（和第 3 節共用 `DetailModal`）。寫入 1 個 |
| 6 | 排名 | 可行 | 0 個 |

## 1. 片頭與片尾的位置

### 結論

有條件可行。

- 片尾位置：可行。omniplay 已經讀 Falcor 的 `creditsOffset`。
- 前情提要：可行。條件是新增 GraphQL `PlayerMetadataData` 請求。
- 片頭：目前沒有確認過的來源。只有 manifest 可能有這個資料，要等 qa 確認（第 7 節第 1 項）。

### 資料在哪裡

| 資料 | 請求 | 欄位 | 來源 |
|---|---|---|---|
| 片尾開始（秒） | Falcor `videos` 與 `seasons` 的集清單 | `creditsOffset` | `src/catalog.rs:30-31`、`:514-517`、`:544`、`:603` |
| 前情提要的開始與結束（毫秒） | GraphQL `PlayerMetadataData` | `entities[].startRecapOffsetMs`、`endRecapOffsetMs` | obs 第 111 行 |
| 片尾名單的開始與結束（毫秒） | GraphQL `PlayerMetadataData` | `entities[].startCreditOffsetMs`、`endCreditOffsetMs` | obs 第 111 行 |
| 內容的邏輯結尾（秒） | GraphQL `PlaybackStartData`、`PlayerMetadataData` | `logicalEndOffsetSec` | obs 第 108、111 行 |
| 片頭 | 推定是 manifest | 不明 | obs 第 117 行 |
| 前情提要與片尾（附加元件的做法） | shakti `/metadata` | `skipMarkers.recap`、`skipMarkers.credit` 的 `start`、`end` | 附加元件 `services/playback/markers.py:10-12`、`:39-52`，`services/nfsession/nfsession_ops.py:209-223` |

### omniplay 現有的 manifest

- omniplay 每次播放送 1 個 manifest 請求（`src/msl.rs:466-519`）。
- 回應只讀 `movieId`、`duration` 與 3 種 track（`src/nfsource.rs:300-313`）。其他欄位沒有讀，也不印出欄位名稱。
- `docs/player/msl.md` 8.4 節列出附加元件讀的頂層欄位。這些欄位沒有片頭或片尾的位置。
- 附加元件的 manifest 程式（`services/nfsession/msl/converter.py`、`msl_handler.py`）不讀位置標記。
- 附加元件的跳過功能只用 `/metadata` 的 `skipMarkers`。區段只有 `credit` 與 `recap`，沒有 intro（`services/playback/markers.py:10`）。
- 結論：用現有資料，不能判斷 manifest 有沒有片頭位置。

### 請求數

- 片尾位置：0 個。現有的詳細頁與集清單請求已經帶 `creditsOffset`。
- 前情提要：每次播放加 1 個 `PlayerMetadataData`。
- 片頭：manifest 有這個欄位時，0 個。manifest 沒有時，目前沒有來源。
- 不用 shakti `/metadata`。obs 的請求清單沒有它（obs 第 106-115 行），不符合決定 74。

### 風險

- persisted query 的 id 是網頁 UI 的常數。網頁 UI 改版時，id 可能失效（`src/catalog_gql.rs:13-18`）。
- obs 第 2 集在 5.9 秒出現「略過介紹」，元件名稱是 `player-skip-intro`（obs 第 119 行）。這個按鈕可能是前情提要，不是片頭。要 qa 比對（第 7 節第 2 項）。
- manifest 的欄位沒有公開文件。服務改格式時，按鈕不顯示。REQ-UX-030 允許沒有資料就不顯示。
- 要確認 manifest 的欄位名稱，omniplay 目前沒有工具。swe 要先加 1 個除錯輸出，只印欄位名稱，不印數值。lead 決定是否派工。

## 2. 下一集與片尾推薦

### 結論

- 下一集：可行。下一集的 id 與片尾位置都用現有的 Falcor 資料，不用 postplay。
- 倒數秒數：可行。用固定的 5 秒（REQ-UX-031）。要用服務的秒數時，加 1 個 postplay 請求。
- 電影的片尾推薦：有條件可行。電影的 postplay 沒有觀察（obs 第 140 行）。替代來源是第 3 節 `DetailModal` 的 `similars`。

### 資料在哪裡

| 資料 | 請求 | 欄位 | 來源 |
|---|---|---|---|
| 下一集的 id | Falcor `seasons/<id>/episodes` | 集清單的順序與 `summary.id` | `src/catalog.rs:577-611` |
| 本季最後 1 集的下一集 | Falcor `seasonList`，再取下一季的 `episodes` | 季清單的順序，下一季集清單的第 1 集 | `src/catalog.rs:553-575`、`:577-611` |
| 下一集的 track | GraphQL `PlayerMetadataTrackIds` | `nextEpisodeTrackId` | obs 第 112 行 |
| 倒數秒數 | Falcor `["videos",<id>,"postplay"]` | `currentEpisodeSeamlessData.seamlessCountdownSeconds` | obs 第 132 行 |
| 按鈕出現的位置 | 同上 | `currentEpisodeSeamlessData.seamlessStart`、`seamlessStartMillis` | obs 第 132 行 |
| 自動播放 | 同上 | `autoplay`、`autoplaySeconds` | obs 第 142 行 |
| 片尾推薦與下一集卡片 | 同上 | `items[]`、`items[].actions[]` | obs 第 141-145 行 |

### 網頁用戶端什麼時候送

- 播放開始後 2.7 秒送 postplay（obs 第 115 行）。片尾還沒到就先取得資料。
- 請求送到 `/nq/website/memberapi/release/pathEvaluator`（obs 第 109、115 行）。
- omniplay 的 Falcor 請求也送到 memberapi 的 `pathEvaluator`（`src/catalog.rs:742`）。2 個路徑字首是否相同，qa 待確認（第 7 節第 4 項）。

### omniplay 現在有沒有送

- postplay：沒有送。
- 集清單與 `creditsOffset`：有送（`src/catalog.rs:577-611`）。

### 請求數

- 下一集，倒數固定 5 秒：0 個。本季最後 1 集時，下一季的集清單有快取就是 0 個，沒有快取加 1 到 2 個（`seasons`、`episodes`）。
- 用服務的倒數秒數，或用 postplay 的電影推薦：每次播放加 1 個 Falcor 請求。時間照網頁用戶端，在播放開始後送。
- 電影推薦改用 `similars`：開詳細頁時已經取得，0 個（第 3 節）。

### 風險

- 片尾位置有 3 個候選值：Falcor `creditsOffset`、GraphQL `logicalEndOffsetSec`、postplay `seamlessStart`。obs 的按鈕在 3825 秒出現（obs 第 127 行），3 個值都沒有記錄。qa 比對後，lead 決定用哪一個（第 7 節第 3 項）。
- 決定 74 寫 UX-NEXT 用 `creditsOffset`。如果它和按鈕的時間差很多，改用 `seamlessStart`。這時每次播放加 1 個 postplay 請求。
- postplay 的 `items[]` 只在影集觀察過。電影的結構不明（第 7 節第 5 項）。
- `items[].actions[]` 有 `bookmarkPosition`、`ignoreBookmark`。omniplay 的開始位置規則在 `src/playreport.rs:73`。2 個規則可能不同。
- 自動播放下一集會更新下一集的書籤（obs 第 136 行）。這是預期行為。

## 3. 演員、類型、類似內容

### 結論

有條件可行。條件是取得 `DetailModal` 與 `VideoDetailsModalSimilars` 的 persisted query id 與版本。obs 沒有記錄這 2 個值。

### 資料在哪裡

| 資料 | 請求 | 欄位 | 來源 |
|---|---|---|---|
| 演員 | GraphQL `DetailModal` | `data.unifiedEntities[].cast.edges[].node`：`personId`、`name` | obs 第 58 行 |
| 導演、主創、編劇 | 同上 | `directors`、`creators`、`writers` | obs 第 59 行 |
| 類型 | 同上 | `genreTags.edges[].node`：`genreId`、`name` | obs 第 60 行 |
| 氣氛標籤 | 同上 | `moodTags[]`：`id`、`displayName`、`isMood`、`isDisplayable` | obs 第 61 行 |
| 類似內容的 id | 同上 | `similars[].videoId` | obs 第 62 行 |
| 類似內容的片名與海報 | GraphQL `VideoDetailsModalSimilars` | `data.entities[]`，變數 `ids` | obs 第 63 行 |

### 和 `catalog_gql.rs` 共用

| 現有的程式 | 位置 | 共用方法 |
|---|---|---|
| header | `src/catalog_gql.rs:26-48` `headers` | 原樣共用 |
| 送出、重試、錯誤注入 | `src/catalog.rs:757-773` `post_retry` | 原樣共用 |
| HTTP 401 或 404 時重讀 `/browse` | `src/catalog.rs:634-656` `search_ids` | 抽出成 1 個共用函式，搜尋也改用它 |
| GraphQL `errors` 的處理 | `src/catalog_gql.rs:120` `GqlError` | 原樣共用 |
| 本文 | `src/catalog_gql.rs:99-115` `search_body` | 新增 `DetailModal` 與類似內容的本文函式。每個 operation 有自己的 id 與版本常數 |
| GraphQL id 轉成片名與海報 | `src/catalog.rs:659-676` `search_titles` | 類似內容可以用同樣做法，不用 `VideoDetailsModalSimilars` |

新的本文與解析函式放在哪個檔，由 lead 依「一個功能一個檔」決定（`AGENTS.md`）。

### 請求數

- 現在開詳細頁送 1 個 Falcor 請求（`src/catalog.rs:510-552`）。
- 演員與類型：加 1 個 GraphQL `DetailModal`。
- 類似內容的片名與海報：加 1 個。做法 A 是 `VideoDetailsModalSimilars`，和網頁用戶端相同。做法 B 是 Falcor `videos`，和搜尋相同。
- 合計每次開詳細頁加 2 個。詳細頁快取 60 分鐘（`src/catalog.rs:25`），同一部片再開不送。
- 另一個做法：在現有的 Falcor 詳細頁請求加 `cast`、`genres` 路徑（附加元件 `utils/api_paths.py:55-56`）。請求數加 0 個。obs 沒有看到網頁用戶端送這些路徑，所以不符合決定 74。要用時，由 lead 決定。

### 風險

- persisted query 失效的風險和第 1 節相同。2 個 operation 的 id 要分開維護。
- `DetailModal` 有 16 個變數（obs 第 68 行），obs 只記了名稱。少送或送錯的結果不明。
- `DetailModal` 的片子 id 是變數 `unifiedEntityId`。Falcor 用數字 id。2 種 id 怎麼對應，qa 待確認（第 7 節第 7 項）。
- obs 的 GraphQL 請求送到 `www` 主機。omniplay 的搜尋送到另一個主機（`src/catalog_gql.rs:11`）。`DetailModal` 能不能送到 omniplay 現用的主機，qa 待確認（第 7 節第 6 項）。
- 演員與類型只放記憶體，不寫檔（REQ-BRW-071）。

## 4. 主打區

### 結論

可行，不加請求。建議用現有 Falcor 首頁請求中的 billboard 排。不解析 `/browse` 的內嵌資料。

### 資料在哪裡

| 來源 | 欄位 | omniplay 的現況 | 來源 |
|---|---|---|---|
| Falcor 首頁請求 `loco` | `componentSummary.context` 是 `billboard` 的排，排內的第 1 個項目 | 已經取得，之後丟掉（`src/catalog.rs:422`） | `docs/catalog/api.md:212`、`:221` |
| `/browse` HTML 內嵌的 GraphQL 快取 | `pinotBrowsePage` 的 `PinotSingleItemSection`，型別 `PinotStandardBillboardEntityTreatment`：`promotedEntity`、`contextualSynopsis`、`contextualArtwork` | 有 GET `/browse`，只解析 `reactContext`（`src/msl.rs:167-215`） | obs 第 88-90 行 |

### 做法 A（建議）：Falcor billboard 排

1. `fetch_home` 不丟掉 billboard 排，改存成主打資料（`src/catalog.rs:403-440`）。
2. 首頁請求已經取得前幾排項目的片名與海報（`src/catalog.rs:403-410`、`:809-817`）。欄位是 `ITEM_FIELDS`（`src/catalog.rs:29`）。Falcor 的 `summary` 只有 `id` 與 `type`，不是簡介（`src/catalog.rs:526`）。
3. 主打區要背景圖與完整簡介。在同一個首頁請求加 billboard 項目的 `synopsis` 與 `boxarts _1920x1080` 路徑。詳細頁已經用這 2 個欄位（`src/catalog.rs:514-518`）。
4. 這個做法不加請求。首頁請求多 2 條路徑。

### 做法 B：解析 `/browse` 的內嵌資料

- omniplay 只在啟動與重新讀取時取得 `/browse`（`src/msl.rs:151-165`、`src/catalog.rs:775-785`）。
- 首頁快取 10 分鐘（`src/catalog.rs:24`）。首頁更新時，`/browse` 不跟著更新，2 份資料會不同步。
- 內嵌資料的變數名稱與格式沒有記錄。要新寫 1 個解析器。
- 請求數加 0 個。

### 風險

- 做法 A 的主打片可能和網頁版不同。網頁版的主打區來自 GraphQL `pinotBrowsePage`。片子不同時，功能仍然可用。
- billboard 排可能有 2 個以上。程式的測試資料已經有 3 個 billboard 排的情形（`src/catalog.rs:1321-1327`）。取第 1 個。
- 查詢字串有 `isVolatileBillboardsEnabled=true`（`src/catalog.rs:35`）。主打片每次可能不同，不影響功能。
- 網頁版的主打區自動播放預告，會取得 license（obs 第 166 行）。omniplay 不播放預告，不占播放名額。REQ-UX-001 沒有要求預告。
- 主打區不用片名標誌圖（REQ-BRW-072），只用 `boxarts`。

## 5. 我的清單

寫入會改使用者帳號的資料。lead 決定前，不實作寫入。

### 結論

- 讀取：可行。首頁與卡片用首頁的清單排，不加請求。詳細頁用 `DetailModal` 的 `isInPlaylist`，和第 3 節共用同 1 個請求，不另外加請求。
- 寫入：技術上可行，每次操作加 1 個 GraphQL 請求。實作前由 lead 決定。

### 讀取

| 資料 | 請求 | 欄位 | 來源 |
|---|---|---|---|
| 我的清單排 | Falcor 首頁 `loco` | `componentSummary.context` 是 `queue` 的排 | `docs/catalog/api.md:212`、`:223`。omniplay 已經取得（`src/catalog.rs:403-440`） |
| 詳細頁的單片狀態 | GraphQL `DetailModal`、`AddToPlaylist` 的回應 | `isInPlaylist` | obs 第 77、84 行 |

- 首頁與展開卡片：片子 id 在清單排的項目中，就是在清單。用現有的首頁請求，請求數加 0 個。
- 詳細頁：用 `DetailModal` 的 `isInPlaylist`。第 3 節已經採用 `DetailModal`，這裡共用同 1 個請求，不另外加請求。
- 清單排只有前 `per_row` 個項目在首頁請求中（`src/catalog.rs:403-410`）。清單比這個長時，卡片的狀態要讀清單排的其他頁（`src/catalog.rs:458-490` `row`），每頁加 1 個 Falcor 請求。
- 替代做法：在現有的 Falcor 詳細頁請求加 `queue` 欄位，讀 `queue.value.inQueue`（附加元件 `services/nfsession/directorybuilder/dir_path_requests.py:46`）。請求數加 0 個。obs 沒有看到網頁用戶端送這個欄位，所以不符合決定 74。和第 3 節的 `cast`、`genres` 相同，要用時由 lead 決定。
- omniplay 丟掉長度是 0 的排（`src/catalog.rs:422`）。清單是空的時，首頁沒有我的清單排。第 1 次加入後，要重抓首頁，這一排才出現。

### 寫入的請求與變數

| 動作 | 請求 | 變數名稱 | 回應 | 來源 |
|---|---|---|---|---|
| 加入 | POST `/graphql` `AddToPlaylist` | `entityId`、`trackId` | `data.addEntityToPlaylist.entity.isInPlaylist` | obs 第 77 行 |
| 移除 | POST `/graphql` `RemoveFromPlaylist` | `entityId`、`trackId` | `data.removeEntityFromPlaylist.entity.isInPlaylist` | obs 第 78 行 |

- 附加元件用 shakti `playlistop`（`utils/api_requests.py:153-171`、`services/nfsession/session/endpoints.py:133-139`）。obs 沒有看到網頁用戶端送它，不符合決定 74。不用。
- `trackId`：omniplay 的詳細頁已經讀 `trackIds.trackId_jaw`（`src/catalog.rs:546`）。網頁用戶端送的值是不是同一個，qa 待確認（第 7 節第 8 項）。
- `entityId`：是數字 id 還是 `unifiedEntityId`，qa 待確認（第 7 節第 8 項）。

### 請求數

- 每次加入或移除：加 1 個 GraphQL 請求。
- 首頁的清單排：清掉 `queue` 排的快取，做法同 `invalidate_after_play`（`src/catalog.rs:704-718`）。下次顯示首頁時加 1 個 Falcor 請求。
- 清單從空變成有內容：重抓首頁，加 1 個 Falcor 請求。
- 網頁用戶端移除後重送 1 次 `DetailModal`（obs 第 81 行）。omniplay 用回應的 `isInPlaylist` 更新按鈕，不重送。

### 風險

| 風險 | 結果 | 對策 |
|---|---|---|
| 送錯 `entityId` | 別的片加入或移出清單 | 只在使用者按按鈕時送。回應的 `videoId` 和送出的 id 不同時，記錄錯誤並還原 |
| 設定檔不對 | 改到別的設定檔的清單 | header 的設定檔 guid 用目前設定檔（`src/catalog_gql.rs:35`）。切換設定檔後，先重讀 `/browse` |
| 重複送出 | 連按 2 次，變成加入後又移除 | 送出後到收到回應前，停用按鈕 |
| 還原後順序改變 | 移除後再加入，片子可能排到清單最前面 | 原本的順序不能還原。qa 實測只用原本不在清單的片 |
| 提醒清單 | `isInRemindMeList` 是另一個清單，給還沒上架的片 | 不處理。按鈕只看 `isInPlaylist` |
| 其他裝置 | 清單在同一個設定檔的所有裝置同步 | 這是預期行為 |
| 自動測試改到真實帳號 | 開發測試改了使用者的清單 | 開發測試只用假資料（`--fake tests/fixtures/browse`）。真實帳號只由 qa 實測 |
| persisted query 失效 | 加入或移除失敗 | 顯示錯誤，按鈕回到原狀態。不改用 `playlistop` |

### 還原方法

1. 操作前，記下片子的 `isInPlaylist`。
2. 要還原加入：送 `RemoveFromPlaylist`，用同一個 `entityId` 與 `trackId`。
3. 要還原移除：送 `AddToPlaylist`。片子在清單中的位置可能改變。
4. 重新取得 `DetailModal` 或 Falcor `queue`。確認 `isInPlaylist` 和步驟 1 相同。

## 6. 排名

### 結論

可行，不加請求。名次是排內的順序，從 1 開始。

### 資料在哪裡

| 來源 | 怎麼判斷是排名排 | 名次 | 來源 |
|---|---|---|---|
| Falcor 首頁 | `componentSummary.context` 是 `topTen` | 項目在排內的索引加 1 | `docs/catalog/api.md:212`、`:223`，`src/catalog.rs:110-111` |
| GraphQL `FetchMoreSections` | 項目型別是 `PinotRankedBoxshotEntityTreatment` | 沒有名次欄位，推定是順序 | obs 第 95-96 行 |

- omniplay 的首頁用 Falcor，不用 `FetchMoreSections`。查詢字串已經有 `isTop10Supported=true`（`src/catalog.rs:35`）。
- `list_entries` 依原始索引排序（`src/catalog.rs:907-922`）。`parse_titles` 保留這個順序（`src/catalog.rs:971-975`）。
- `parse_title` 失敗的項目會從 `Row.items` 移除。這時過濾後的索引會往前移。名次要用 `list_entries` 的原始索引。
- `parse_titles` 回傳時丟掉原始索引（`src/catalog.rs:974`）。要用原始索引時，實作要在 `Row.items` 的項目加上索引，或另外存 1 份索引。

### 請求數

0 個。

### 風險

- 排名排可能有 2 排以上，例如電影 1 排、節目 1 排。obs 畫面有 14 張排名海報（obs 第 96 行），所以可能有 2 排。排名排的 `context` 名稱，qa 待確認（第 7 節第 9 項）。
- REQ-UX-005 只顯示 1 到 10。排內超過 10 個項目時，只有前 10 個顯示數字。
- 網頁版有 `imageParamsForRankedBoxart`（obs 第 93 行）。排名海報可能是含數字的專用圖。omniplay 自己畫數字，用一般海報（REQ-UX-005）。

## 7. qa 待確認

規則：只記錄欄位名稱、型別、是或否、秒數差。不記錄 cookie、token、URL 參數值與原始回應。網頁版的項目照決定 73 的做法觀察，看首頁或詳細頁也先申請租約（lead 在 issue #138 的留言）。

| # | 項目 | 請求 | 要看的欄位 | 記錄什麼 | 前提 |
|---|---|---|---|---|---|
| 1 | manifest 有沒有片頭位置 | omniplay 的 manifest 請求 | 回應全部的欄位名稱。找名稱含 `intro`、`skip`、`marker`、`recap`、`credit`、`Offset` 的欄位 | 欄位名稱與型別 | swe 先加只印欄位名稱的除錯輸出（第 1 節） |
| 2 | 「略過介紹」對應什麼區段 | 網頁版第 2 集的 GraphQL `PlayerMetadataData` | `startRecapOffsetMs`、`endRecapOffsetMs` | 按鈕出現的 5.9 秒在不在這個區間 | 播放租約 |
| 3 | 片尾位置用哪個值 | Falcor `videos` 的 `creditsOffset`，`PlayerMetadataData` 的 `startCreditOffsetMs` 與 `logicalEndOffsetSec`，postplay 的 `seamlessStart` | 4 個值 | 每個值和按鈕出現位置的秒數差 | 播放租約 |
| 4 | postplay 的請求格式 | 網頁版的 `pathEvaluator` postplay 請求 | `postplay` 之後的路徑元素、查詢字串的參數名稱、路徑字首 | 名稱 | 播放租約 |
| 5 | 電影的片尾推薦 | 網頁版播電影時的 postplay | 頂層 `type`、`items[].type`、`items[]` 的欄位名稱 | 名稱與項目數 | 播放租約 |
| 6 | GraphQL 主機 | 網頁版的 `SearchPageQueryResults` 與 `DetailModal` | 請求的主機 | 主機名稱 | 租約 |
| 7 | `DetailModal` 的格式 | 網頁版的 `DetailModal` 與 `VideoDetailsModalSimilars` | `extensions.persistedQuery` 的 `id` 與 `version`，16 個變數的型別，`unifiedEntityId` 的格式 | id、版本、型別、格式（純數字或有字首） | 租約 |
| 8 | 我的清單的變數 | 網頁版的 `AddToPlaylist`、`RemoveFromPlaylist` | `extensions.persistedQuery` 的 `id` 與 `version`，`entityId` 的格式，`trackId` 和哪個回應的欄位相同 | id、版本、格式、欄位名稱 | 租約。會改帳號資料，lead 先決定。只用原本不在清單的片，做完移除 |
| 9 | 排名排的 `context` | omniplay `catalog home 50` | 每排的 `[context]` 與排名稱 | 和網頁版排名排的排名稱比對，記下 `context` | 不播放。排名稱含設定檔名稱時不寫出（obs 第 170 行） |
| 10 | 主打片是否相同 | Falcor billboard 排與網頁版的 `promotedEntity` | 片子 id | 相同或不同 | UX-HOME 實作後 |
