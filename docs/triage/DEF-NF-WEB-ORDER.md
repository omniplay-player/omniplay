# DEF-NF-WEB-ORDER：Netflix 首頁的排與搜尋結果和網頁版不同

lead 交接單 `wt/lead-build/triage-nf-web-order.md`（lead 決定 108 第 2 項）。triage，2026-12-17。第 1 步：只查程式與公開協定，沒有用帳號，沒有送 Netflix 的請求。

## 1. 結論

首頁（確定的部分）：

- omniplay 和網頁版用不同的 API 取首頁。
  - omniplay 用舊的 Falcor 路徑 `["loco", …]`（`src/catalog.rs` 485 行 `fetch_home`）。這個做法取自 Kodi 的 `plugin.video.netflix`（`docs/catalog/api.md` 2.1 節）。
  - 網頁版用 GraphQL 的 Pinot 頁面。前 8 個區塊內嵌在 `GET /browse` 的 HTML（根欄位 `pinotBrowsePage(...)`），其他排用 `POST /graphql` `FetchMoreSections` 載入（`docs/qa/R-UXDATA-obs.md` A4 節，qa 2026-12-15 觀察）。
- 2 邊的排名稱只有「繼續觀看」相同。如果只是個人化或時間差，2 邊的排名稱會大多相同，只是順序或片子不同。所以 2 邊不是同一份排清單，主因是 API 不同。
- 搜尋也是同一種情況：Netflix 已經把搜尋從 Falcor 移到 GraphQL（DEF-SEARCH，2026-12-14）。首頁在網頁版也已經改成 GraphQL，但 omniplay 還在用 Falcor。

首頁（[不確定]）：

- `loco` 和 `pinotBrowsePage` 在服務端是不是 2 套不同的排清單產生方式。依據只有上面的現象，沒有服務端的文件。
- 改成 Pinot 之後，是否就和網頁版相同。個人化、A/B 分組、時間差仍可能造成少量差異（第 4 節的觀察會量）。

搜尋：

- omniplay 已經用網頁版的 GraphQL `SearchPageQueryResults`，請求格式在 2026-08 到 09 取自網頁版（`src/catalog_gql.rs` 12 到 17 行）。
- 2 邊的不同不能從程式判斷。可能的原因有 3 個（第 3 節）。要比對網頁版現在的請求，才能判斷（第 4 節）。

## 2. 首頁的證據

| 項目 | omniplay | 網頁版 |
|---|---|---|
| 請求 | `POST shakti …/pathEvaluator`，路徑 `["loco","componentSummary"]`、`["loco",{from,to},…]` | `GET /browse` 的 HTML 內嵌 GraphQL 快取，加上 `POST /graphql` `FetchMoreSections` |
| 排的型別 | `lists.<id>.componentSummary`（`context`、`displayName`、`length`） | `PinotCarouselSection`（`displayString`、`entities`、`sectionTreatment`） |
| 主打區 | `context == "billboard"` 的排 | `PinotSingleItemSection`，`PinotStandardBillboardEntityTreatment` |
| 排名排 | `context` 是 `topTen` 等 | `PinotRankedBoxshotEntityTreatment` |
| 排數 | `rows + HOME_SLACK` | 捲到底共 48 排（6 次 `FetchMoreSections`） |
| 來源 | Kodi 外掛（`dirbuilder/dir_path_requests.py`） | qa 觀察 R-UXDATA A4 |

- omniplay 已經讀 `/browse` 的 HTML（取 `reactContext` 的 `authURL`，`src/catalog.rs` 929 行 `read_site_page`）。內嵌的 GraphQL 快取在同一份 HTML 中，不需要多送請求。
- 這個改法在決定 56 的範圍內：它就是網頁用戶端（Chrome on Linux）的請求，不宣稱其他裝置。

## 3. 搜尋的可能原因

| 編號 | 原因 | 怎麼判斷 |
|---|---|---|
| S1 | persisted query 的 `id` 或 `version` 已經不是網頁版現在用的。舊的 id 仍可以用，但服務的排序可能不同 | 比對網頁版現在的 `extensions.persistedQuery`（第 4 節 O2） |
| S2 | `variables.options` 不同。omniplay 每次請求用新的 `session.id`，`maxTotalSections` 是 2，`pageCapabilities` 是 2026-08 的版本 | 比對網頁版的 `options` 結構與數值 |
| S3 | 個人化或時間差。網頁版自己重新搜尋 1 次，結果也可能不同 | 網頁版同一個詞搜尋 2 次，相隔 1 分鐘，比較前 5 筆 |

- omniplay 的處理不改變順序：只取 `PinotGallerySection` 中 `Movie`、`Show` 的 `videoId`，依回應順序，去掉重複（`src/catalog_gql.rs` 141 到 165 行）。片名與海報再用 Falcor `videos` 取，順序照 id（`src/catalog.rs` 786 行）。網頁版的搜尋頁也是這個 gallery。
- qa 記錄 Netflix 每次都是 `count=47`。這是 `SEARCH_MAX`（47）的上限，不是錯誤。

## 4. 觀察計畫（交 lead，由 qa 執行）

只開網頁，不播放。用 CDP 的 Network 事件，方法照 R-UXDATA。記錄程式在寫檔前過濾：

- 只記主機、路徑、METHOD、狀態碼、GraphQL 的 operation 名稱、變數名稱、header 名稱、回應的欄位名稱。
- 例外：下面標「記值」的項目記值。這些是網頁 App 的常數，不是帳號資料。
- 自我掃描照 R-UXNAV（`eyJ`、`Bearer`、`@`、`http`、`NetflixId`、`psid=`、`hmac=`、UUID）。persisted query 的 `id` 是 UUID，路徑 `extensions.persistedQuery.id` 除外（同 `pq_id` 的例外，lead 決定）。其他命中時不寫檔，只印「樣式名稱 @ 欄位路徑」。

O1 首頁：

1. 開 `https://www.netflix.com/browse`（同一個設定檔），捲到底。
2. 內嵌的快取：記錄 `pinotBrowsePage` 的參數名稱，與第 1 個 `PinotCarouselSection` 的欄位名稱。記錄這份快取在 HTML 中的位置：哪個 `<script>`、哪個全域變數名稱（記值）。
3. `FetchMoreSections`：記錄 `extensions.persistedQuery` 的 `id` 與 `version`（記值），變數名稱，與 `sectionCount`、`pageSize`、`carouselPageSize` 的數值（記值）。
4. `FetchMoreSections` 的 header 名稱，與 `X-Netflix.*`、`x-netflix.*` 開頭的 header 名稱。
5. 同一分鐘內執行 `omniplay-rc browse`，記錄前 10 排的名稱。網頁版前 10 排的名稱也記錄。排名稱不是帳號資料，M1 已經比對過。
6. 1 分鐘後重新整理網頁版，再記 1 次前 10 排的名稱（量 S3 的個人化與時間差）。

O2 搜尋：

1. 用 M2 的 6 個關鍵字中的 2 個（中文 1 個、英文 1 個）。
2. 記錄 `SearchPageQueryResults` 的下列項目：
   - `extensions.persistedQuery` 的 `id` 與 `version`（記值）。
   - `variables` 的名稱。
   - `options` 的結構。`pageSize`、`maxTotalSections`、`maxTotalEntities`、`canHandleEntityKinds` 記值。
   - `session.id` 只記「有、UUID」。
3. 記錄網頁版打字時送了幾次請求、`session.id` 是否在同一次搜尋中重複使用。
4. 同一個詞在網頁版搜尋 2 次（中間重新整理頁面，相隔 1 分鐘），在 omniplay 搜尋 2 次。記錄 4 次的前 5 筆片名。

判讀（triage 收到後做）：

| 結果 | 判斷 |
|---|---|
| O1 第 6 項：網頁版重新整理後排名稱大多不變 | 排清單穩定。omniplay 的不同來自 API，照第 5 節修正 |
| O1 第 6 項：網頁版自己也大幅改變 | 個人化或時間差為主。pm 依結果改 REQ-UX-052 的驗收 |
| O2：persisted query 的 id 或 version 和 omniplay 不同 | 修正 S1：更新常數 |
| O2：`options` 不同 | 修正 S2：照網頁版的值 |
| O2：網頁版 2 次結果也不同 | S3。pm 依結果改驗收（例如只比對前 5 筆的集合，不比順序） |

## 5. 修正方向（觀察後再定案，交 lead）

觀察結果支持第 1 節的結論時，派工如下。範圍大，建議分成 2 個任務。

### 5.1 DEF-NF-WEB-ORDER-HOME：首頁改用 Pinot

**Scope:** 新檔 `src/catalog_pinot.rs`（在 `src/lib.rs` 加 1 行），`src/catalog.rs` 的 `fetch_home`、`row`、`row_op`、`read_site_page`。

**Steps:**

1. `read_site_page` 讀 `/browse` 時，同時取出內嵌的 GraphQL 快取（O1 第 2 項的位置）。只留在記憶體中。
2. `catalog_pinot.rs` 讀 `pinotBrowsePage` 的區塊：`PinotCarouselSection` 轉成 `Row`（`displayString` 轉成 `name`，`entities` 的 `unifiedEntity.videoId` 轉成片名 id），`PinotSingleItemSection` 轉成 `Billboard`。排名就是區塊的順序。
3. 內嵌的區塊不夠 `rows` 時，用 `FetchMoreSections`（O1 第 3 項的常數）取下一批。
4. 片名與海報照搜尋的做法，用 Falcor `videos` 取（`search_titles`）。
5. 「繼續觀看」排的書籤位置照現有的 Falcor 路徑取（`docs/catalog/api.md` 2.6 節），用排的 `context` 或 `sectionTreatment` 對應。對應方式由 swe 依 O1 的欄位決定。
6. 整排分頁（`row`、`row_op`）改用區塊的 cursor。規則照 `docs/catalog/api.md` 6.2 節（排不見時回 `StaleRow`）。
7. Pinot 失敗時回錯誤，不改用 `loco`。理由和搜尋相同：舊路徑的結果和網頁版不同，使用者會誤判。
8. 更新 `docs/catalog/api.md` 2.1 節。

**Acceptance Criteria:**

1. `cargo test`：用 O1 的欄位結構做的假 HTML 與假 `FetchMoreSections` 回應。排名稱、順序、每排的片名 id、主打區都正確。
2. `cargo test`：內嵌的區塊不夠時，送 `FetchMoreSections` 1 次以上。HTML 沒有快取時回錯誤，不送 `loco`。
3. qa 帳號實測：同一分鐘內比對網頁版與 omniplay 的前 10 排。排名稱相同的數量 ≥ 網頁版自己重新整理前後相同的數量（O1 第 6 項）。
4. `browse --fake` 的流程不變（M1 的條件 5）。

**一行試播：**

```
tools/headless.sh ./target/release/omniplay browse --fake tests/fixtures/browse
```

### 5.2 DEF-NF-WEB-ORDER-SEARCH：搜尋請求照網頁版現在的值

**Scope:** `src/catalog_gql.rs`、`docs/catalog/api.md` 2.5 節。

**Steps:**

1. 依 O2 更新 `SEARCH_QUERY_ID`、`SEARCH_QUERY_VERSION`、`search_options` 的不同處。
2. `session.id` 照 O2 第 3 項的網頁版行為。

**Acceptance Criteria:**

1. `cargo test`：本文的 `extensions` 與 `options` 等於 O2 記錄的值。
2. qa 帳號實測：用 O2 的 2 個詞比較前 5 筆。omniplay 和網頁版相同的數量 ≥ 網頁版 2 次搜尋相同的數量。

**一行試播：**

```
cargo test --release --lib catalog_gql
```

## 6. 給 pm

- 首頁：不是只有個人化或時間差。API 不同是可以修的原因（第 1 節）。建議維持本任務，觀察（第 4 節）後依第 5.1 節派工。
- 搜尋：原因還不能判斷。O2 的結果出來後再決定修正，或改 REQ-UX-052 的驗收。

## 7. 觀察 O1、O2 的判讀（2026-12-17）

來源：`docs/qa/DEF-NF-WEB-ORDER-obs.md`（qa 5176664）。沒有播放。

### 7.1 首頁：網頁版自己每次載入都不同

| 比較 | 相同的排名稱 |
|---|---|
| 網頁版 03:00:01 和 80 秒後重新整理（讀到 8 排） | 3 個，其中 2 個位置不同 |
| 網頁版 03:00:01 和 omniplay（各 10 排） | 1 個（「請繼續觀賞」） |
| 網頁版 2 次的 15 個名稱和 omniplay 的 10 個 | 1 個（同上） |

判斷：

- 網頁版重新整理後，前 8 排中有 5 排改變。所以首頁的排名稱與順序每次載入都會變。這是服務的個人化與輪替，不是 omniplay 的缺陷。
- REQ-MSV-001 的「排名與順序和網頁版相同」不能用來驗收。這個現象 omniplay 修不了。
- 第 1 節的 API 不同（`loco` 對 Pinot）仍然成立。omniplay 和網頁版只有 1 個名稱相同，比網頁版自己 2 次之間的 3 個少。但 2 邊的差異大小和網頁版自己的變動差不多，所以 API 不同的影響量不出來。

建議：

- 給 pm：REQ-MSV-001 與 REQ-UX-052 的首頁驗收，改成不依順序的條件。例如：「繼續觀看」排存在，而且它的片子和網頁版相同。排的種類（繼續觀看、排名排、「因為您觀賞過」）都有。
- 第 5.1 節（首頁改用 Pinot）不列為修正缺陷。它可以當作技術債（Netflix 可能停用舊的 Falcor 路徑），由 lead 決定是否排入。

### 7.2 搜尋：差異是固定的，可以修

| 比較 | 結果 |
|---|---|
| 網頁版 2 次（重新開頁，相隔 99 秒） | 前 5 筆相同，順序相同 |
| omniplay 2 次 | 前 5 筆相同，順序相同 |
| 網頁版和 omniplay | 前 5 筆有 4 筆共同，順序不同。每次都一樣 |

判斷：2 邊各自穩定，差異每次都一樣。所以原因是請求不同（S1、S2），不是個人化或時間差（S3）。請求的差異：

| 項目 | omniplay | 網頁版 |
|---|---|---|
| `persistedQuery.id` | `8d902979-56f2-4886-8c16-f8910f6b52ee` | `2904779b-8938-46ca-90c9-94a45527e40e` |
| `persistedQuery.version` | 102 | 102 |
| 頂層的 `carouselPageSize` | 沒有 | 18 |
| `variables` | 8 個 | 34 個（另有 `enableTheming`、`includeSearchDestinationCards`、`fetchHighResCards`、`channelsCardV2Enabled`、`loceEnabled`、`includeEntryPointSectionBackground`、`carouselAfterCursor`、`carouselVersion`、`eddEnabled` 與 20 個 `imageParamsFor*`） |
| `options.pageCapabilities.base.capabilitiesBySection` | `pinotGallery`、`pinotList` | 另有 `pinotCarousel` |
| `maxTotalSections` | 2 | 24 |
| `pageCapabilities` 的其他欄位 | 沒有 | `canHandleComplexSectionId`、`canSupportPreLaunchGames` |
| `session.id` | 每次請求新的 UUID | 同一個瀏覽器的搜尋都相同，重新開頁後也相同 |

- omniplay 用的 persisted query 是舊的 id。網頁版已經換新的 id，`options` 也多了 `pinotCarousel`。服務依請求的能力組出不同的 section，排序也可能不同。
- **[不確定]** 哪一項造成順序不同。修正時一起照網頁版改。

### 7.3 修正前還要的觀察 O3（交 lead，qa 只開網頁）

O2 只記了結構。swe 要照網頁版送，需要下面的值。這些是網頁 App 的常數，不是帳號資料。

1. 1 個 `SearchPageQueryResults` 請求的 `variables` 全文。下面 2 項不記：`searchTerm` 換成 `<詞>`，`options.session.id` 換成 `<uuid>`。
2. 同一個回應的結構：`data.page.sections.edges[].node.__typename` 的順序，與每個 section 中前 3 個 entity 的 `__typename`。不記片名與 id。
3. 網頁版搜尋頁畫面上第 1 組結果來自第幾個 section（比對 2 的順序與畫面）。
4. 自我掃描照 R-UXNAV。`extensions.persistedQuery.id` 照例外。

### 7.4 修正交接單：DEF-NF-WEB-ORDER-SEARCH（O3 之後派工）

**Scope:** `src/catalog_gql.rs`、`docs/catalog/api.md` 2.5 節。

**Steps:**

1. `SEARCH_QUERY_ID` 改成 `2904779b-8938-46ca-90c9-94a45527e40e`，`SEARCH_QUERY_VERSION` 維持 102。
2. `search_body` 的 `variables` 照 O3 第 1 項。`options.session.id` 在同一個程序中只產生 1 次，之後的搜尋都用同一個（網頁版的行為）。
3. `parse_search` 照 O3 第 2、3 項，讀網頁版畫面上顯示結果的 section。仍然只收 `Movie`、`Show`，依回應順序，去掉重複。
4. 新的 id 失效時的行為不變：回錯誤，不改用舊的 id（`docs/catalog/api.md` 2.5.3 節）。
5. 更新 `docs/catalog/api.md` 2.5 節與 `src/catalog_gql.rs` 開頭的註解（取得日期 2026-12-17）。

**Acceptance Criteria:**

1. `cargo test`：本文的 `extensions`、`variables` 的名稱與值等於 O3 第 1 項（`searchTerm`、`session.id` 除外）。2 次搜尋的 `session.id` 相同。
2. `cargo test`：用 O3 第 2 項的結構做的假回應，取出的 id 順序正確。
3. qa 帳號實測（不開播放頁）：「愛情」與「love」各搜尋 1 次。omniplay 的前 5 筆和網頁版同一分鐘的前 5 筆相同，順序也相同。
4. M2 的 `--fake` 搜尋流程不變。

**一行試播：**

```
cargo test --release --lib catalog_gql
```

### 7.5 給 pm

- 首頁：不是可以修的缺陷（7.1 節）。建議改 REQ-MSV-001、REQ-UX-052 的首頁驗收，不比對排的順序。
- 搜尋：可以修（7.2 節）。O3 之後照 7.4 節派工。

## 8. 觀察 O3 的判讀（2026-12-17）

來源：`docs/qa/DEF-NF-WEB-ORDER-obs.md` 的「O3」一節（qa 1ab1449）。第 7.4 節的交接單可以派工，照本節補充。

### 8.1 和 omniplay 的差異

| 項目 | omniplay | 網頁版 |
|---|---|---|
| gallery 的 `canHandleEntityKinds` | `["VIDEO"]`（2026-08 的舊值） | `MOVIE`、`SHOW`、`EPISODE`、`SEASON`、`SUPPLEMENTAL`、`SPORT_EVENT` |
| gallery 的 entity 處理方式 | `pinotStandardBoxshot`、2 種遊戲、`pinotStandardDestination` | `pinotStandardBoxshot`、2 種遊戲、`pinotChannelBoxshot` |
| 建議清單的 `canHandleEntityKinds` | 有 `VIDEO` | 改成 6 種影片的種類 |
| section 種類 | `pinotGallery`、`pinotList` | 另有 `pinotCarousel`、`pinotCharacter`、`pinotEpisodicPodcast`、`pinotStandardChannel` |
| `maxTotalSections` | 2 | 24 |
| `variables` | 8 個 | 34 個 |

- 「愛情」的回應只有 2 個 section：第 0 個是建議清單（`PinotListSection`，10 個），第 1 個是片子（`PinotGallerySection`，48 個）。這和 omniplay 的解析方式相同：只讀 `PinotGallerySection`。
- 所以順序不同的原因在請求，不在解析。最可能的是 `canHandleEntityKinds`：omniplay 宣告的是舊的 `VIDEO`，服務可能用不同的規則挑選與排序。**[不確定]** 改完後用驗收 3 確認。

### 8.2 第 7.4 節的補充

1. Steps 第 2 項：`variables` 照 qa 報告「O3」第 1 項的 JSON 全文（`docs/qa/DEF-NF-WEB-ORDER-obs.md`）。只換 2 個值：`searchTerm` 換成搜尋詞，`options.session.id` 換成程序中共用的 UUID。不要自己刪減欄位。
2. Steps 第 3 項：仍然只讀 `PinotGallerySection`（O3 第 2、3 項證實它是畫面上的片子）。
3. Steps 第 3 項的種類：網頁版宣告了 `EPISODE`、`SEASON`、`SUPPLEMENTAL`。回應中有這些種類時，現在的 `parse_search` 會略過。改成：
   - `Movie`、`Show`：照舊收。
   - 其他有 `videoId` 的影片種類（`Episode`、`Season`、`Supplemental`）：依回應順序收，`Kind` 照 Falcor `summary.type` 決定。
   - 遊戲、頻道、運動賽事：略過。log 寫略過的種類名稱與數量，不寫片名與 id。
4. 驗收加 1 項：`cargo test` 用含 `Episode` 與 `Game` 的假回應，`Episode` 依順序留下，`Game` 略過。
5. 圖片參數（`imageParamsFor*`）照網頁版送。omniplay 的海報仍然用 Falcor 取，所以畫面不受影響。

## 9. 驗收 5 FAIL 的判讀（2026-12-17）

lead 交接單 `wt/lead-build/triage-nfsearch-a5.md`。來源：`docs/qa/DEF-NF-WEB-ORDER-SEARCH.md`（main `6636518`）。只查程式與 qa 的文件。沒有送 Netflix 的請求。

### 9.1 結論

- 本文已經等於 O3（9.2 節）。所以第 7.2 節「原因是本文不同」的判斷不完整，這是本 triage 的判讀錯誤。
- 剩下的請求差異有 2 個：
  - `session.id`：omniplay 每個程序產生新的值。網頁版的值在重新開頁後仍然相同，表示它存在瀏覽器中。
  - header：網頁版送 10 個 `x-netflix.*`，含 `x-netflix.context.locales`。omniplay 1 個都沒有送，另外送 6 個網頁版沒有記錄的 header（9.3 節）。
- omniplay 3 輪中 1 輪不同，最可能的原因是每個程序換 1 個 `session.id`（9.4 節）。**[不確定]**
- 網頁版自己的前 5 筆在 2 小時內也變了（9.5 節）。所以「同一分鐘前 5 筆相同、順序相同」只有在請求完全相同時才可能達成。
- 47 筆是 omniplay 的上限 `SEARCH_MAX`，不是略過（9.6 節）。
- 英文片名是顯示的差異，不影響順序（9.7 節）。
- 處理：先做觀察 O4（9.8 節），再派修正（9.9 節）。修正後仍不符時，pm 改驗收為比對集合（9.10 節）。

### 9.2 本文和 O3 相同

- `search_body`（`src/catalog_gql.rs` 648 行）把 `SEARCH_VARIABLES` 整段送出，只換 `searchTerm` 與 `options.session.id`。
- 單元測試 `body_matches_web_ui` 讀 `docs/qa/DEF-NF-WEB-ORDER-obs.md` 的 O3 JSON，逐欄比對。`searchTerm` 與 `session.id` 換回佔位字後完全相等（platform 的測試報告：lib 725 passed）。
- `extensions.persistedQuery` 也和 O3 相同（`2904779b-…`，102）。
- `variables` 中沒有語言或地區的欄位。語言只可能來自 header 或 cookie。

### 9.3 header 的差異

網頁版：`docs/qa/DEF-NF-WEB-ORDER-obs.md` O1 第 4 項（`FetchMoreSections`，同一個 GraphQL 端點）。omniplay：`catalog_gql::headers`（`src/catalog_gql.rs` 567 行）。

| header | 網頁版 | omniplay |
|---|---|---|
| `x-netflix.context.locales` | 有 | 沒有 |
| `x-netflix.context.app-version` | 有 | 沒有 |
| `x-netflix.context.hawkins-version` | 有 | 沒有 |
| `x-netflix.context.operation-name` | 有 | 沒有 |
| `x-netflix.context.ui-flavor` | 有 | 沒有 |
| `x-netflix.request.client.context` | 有 | 沒有 |
| `x-netflix.request.id`、`.attempt`、`.toplevel.uuid`、`.originating.url` | 有 | 沒有 |
| `accept-language` | 有 | 沒有 |
| `x-netflix.nq.stack` | 沒有記錄 | 有（`prod`） |
| `x-netflix.request.client.user.guid` | 沒有記錄 | 有（設定檔 guid） |
| `X-Netflix.browserVersion`、`osName`、`osVersion`、`uiVersion` | 沒有記錄 | 有（`/browse` 的值） |

- O1 記的是首頁的 `FetchMoreSections`，不是搜尋。**[不確定]** 搜尋請求的 header 是否相同。
- `x-netflix.context.locales` 與 `accept-language` 很可能影響搜尋的語言比對與排序。omniplay 2 個都沒有送。

### 9.4 omniplay 自己不穩定的原因

- `session_id()`（642 行）在每個程序產生 1 次。`catalog search` 每次是新的程序，所以 3 輪是 3 個不同的 `session.id`。
- O2 第 3 項：網頁版的 `session.id` 在重新開頁後仍然相同。所以它不是每頁新產生的值，而是存在瀏覽器（例如 localStorage 或 cookie）中的長期值。
- 改前 omniplay 用舊的 persisted query，每個請求都換新的 UUID，但 O2 的 2 次結果相同。改後換成網頁版的新查詢，結果開始變動。一個合理的解釋是：新的搜尋服務用 `session.id` 分組（例如實驗分組或個人化），舊的沒有。**[不確定]**
- 第 2 輪的前 5 筆是愛情沒有神話、熾夏、愛情而已、愛情設計。它們和第 1、3 輪差很多，比較像不同的分組，不像小的排序差異。
- 其他每次不同的值：本文中只有 `session.id`。header 中沒有每次不同的值（omniplay 沒有送 `request.id` 等）。

### 9.5 網頁版自己也在變

| 序 | 網頁版 O2（03:04、03:05） | 網頁版 驗收 5（05:2x） |
|---|---|---|
| 1 | 愛情怎麼翻譯？ | 愛情怎麼翻譯？ |
| 2 | 愛情發芽中 | 愛情發芽中 |
| 3 | 秒殺愛情 | 秒殺愛情 |
| 4 | 愛情的溫度 | 夢響年代 |
| 5 | 愛情的理解 | 愛情的溫度 |

- 「love」也一樣：O2 是 Love、Love, Death & Robots、Temperature of Love、Can This Love Be Translated?、First Love 初戀。驗收 5 是 Love、Love, Death & Robots、Can This Love Be Translated?、Temperature of Love、Love Next Door。
- 同一個瀏覽器、同一個設定檔，2 小時後第 4、5 筆不同。所以服務端的排序本來就會隨時間變動。驗收 3 用「同一分鐘」比對是對的，但只要請求有 1 個值不同，結果就可能不同。

### 9.6 47 筆

- `SEARCH_MAX` 是 47（`src/catalog.rs` 21 行）。`Catalog::search` 在 754 行把 id 清單截到 47 個。這是舊的 Falcor 搜尋留下的上限，不是略過。
- 沒有 `skipped GraphQL kinds` 行，表示 48 個都是 `Movie` 或 `Show`。沒有 `without videos entry` 行，表示 47 個都取到片名。
- 不影響前 5 筆。上限可以改成 48（網頁版 `pageSize`），不是必要的修正。

### 9.7 顯示順序與片名語言

- `search_titles`（`src/catalog.rs` 793 行）依 `ids` 的順序組出清單，Falcor 回應的 map 順序不影響結果。`catalog search` 印出的順序就是 GraphQL 回應的順序。
- 片名：omniplay 用 Falcor `videos.<id>.title`，一律是設定檔的語言（中文）。網頁版用 GraphQL 回應中的片名。網頁版「愛情」顯示中文、「love」顯示英文，表示網頁版顯示的是和搜尋詞語言相符的片名。這是顯示的差異，不影響順序。
- qa 比對時要用片子 id，不要用片名。網頁版卡片的 DOM 沒有 id 時，改讀 GraphQL 回應中 section 1 的 `videoId` 順序（9.8 節第 3 項）。

### 9.8 觀察 O4（qa，只開網頁版的搜尋）

只記名稱與下列的值。這些是網頁 App 的常數，不是帳號資料。自我掃描照 R-UXNAV。

1. 搜尋請求 `SearchPageQueryResults` 的 header 名稱全部（`requestWillBeSent` 與 `requestWillBeSentExtraInfo`）。
2. 下列 header 的值：`x-netflix.context.locales`、`x-netflix.context.ui-flavor`、`x-netflix.context.app-version`、`x-netflix.context.hawkins-version`、`accept-language`。`x-netflix.request.client.context` 只記 JSON 的欄位名稱。
3. 「愛情」與「love」各 1 次：記回應 section 1 的前 10 個 `videoId`，與畫面前 5 張卡片的片名。片子 id 不是帳號資料。
4. `session.id` 存在哪裡：在 localStorage、sessionStorage、cookie 的名稱中，找值等於 `session.id` 的那一項，只記名稱與儲存種類，不記值。
5. 關閉瀏覽器再開（同一個瀏覽器設定檔）後，`session.id` 是否相同。只記「相同」或「不同」。

### 9.9 修正方向（O4 之後派工，DEF-NF-WEB-ORDER-SEARCH Redo）

**Scope:** `src/catalog_gql.rs`、`src/catalog.rs`（`SEARCH_MAX` 與存放 `session.id` 的位置）。

**Steps:**

1. `session.id` 照 O4 第 4、5 項：網頁版長期保存時，omniplay 也保存。產生 1 次，存在 catalog 快取目錄中，依設定檔分開，之後的程序都讀同一個值。不寫進 log。
2. header 照 O4 第 1、2 項加上 `x-netflix.context.*` 與 `accept-language`。值用網頁 App 的常數。`x-netflix.request.id` 等每個請求不同的值，照網頁版的格式產生。
3. 不送網頁版沒有的 header。O4 沒有看到 `x-netflix.nq.stack`、`X-Netflix.osName` 等時，移除。
4. `SEARCH_MAX` 改成 48（網頁版 `pageSize`）。選做。

**Acceptance Criteria:**

1. `cargo test`：header 名稱等於 O4 第 1 項（`cookie` 等瀏覽器自動加的除外）。2 個程序的 `session.id` 相同。
2. qa 帳號實測：omniplay 3 輪的前 5 筆相同。和網頁版同一分鐘的前 5 筆用 `videoId` 比對，相同而且順序相同。

### 9.10 給 pm

- 修正後如果 omniplay 自己穩定，但仍和網頁版不同：網頁版自己 2 小時內也會變（9.5 節），而且服務可能依 `session.id` 分組。這時建議驗收改成「前 5 筆的集合至少 4 筆相同，omniplay 3 輪相同」，不比順序。
- 修正前就改驗收也可以，但 omniplay 自己不穩定（9.4 節）仍要修，因為同一個使用者每次搜尋結果不同。

## 10. 觀察 O4 的判讀（2026-12-17）

來源：`docs/qa/DEF-NF-WEB-ORDER-obs.md` 的「O4」（qa 8b99823）。

### 10.1 結論

- **`session.id` 不是原因。** 網頁版關閉瀏覽器後 `session.id` 不同，但回應的前 10 個相同（O4 第 5 項）。所以 9.4 節的推測不成立，9.9 節第 1 步（保存 `session.id`）取消。
- `session.id` 存在 `sessionStorage`，每個分頁 1 個。omniplay 每個程序 1 個，相當於網頁版每個分頁 1 個，已經相同，不用改。
- **剩下的差異只有 header。** 網頁版送 `x-netflix.context.locales: zh-TW` 等 header，omniplay 沒有送。omniplay 另外送 6 個網頁版搜尋請求沒有的 header（O4 第 1 項）。這是最可能的原因。**[不確定]** 要用修正後的實測確認。
- 可以派修正（10.4 節）。開始前要再記 3 個值（10.3 節）。

### 10.2 判讀

- 「愛情」差最多：網頁版前 5 個中，omniplay 只有 3 個。「love」前 2 個相同。搜尋詞是中文時差異較大，和 `locales` 有關的推測相符。**[不確定]**
- 網頁版「love」畫面沒有顯示回應第 2 個（`81365135`）。原因不確定。所以比對用網頁版的**回應**順序（`videoId`），不用畫面。omniplay 是否也要隱藏它，等修正後再看。
- 網頁版的 `app-version` 在 2 個值之間變動，回應卻相同。所以這個值不影響結果。
- `accept-language` 是網頁測試瀏覽器的值（`en-US`），不是 Netflix 設定檔的值。網頁版「love」顯示英文片名，可能和它有關。這只影響顯示的片名，比對用 `videoId` 就不受影響。

header 的值和 omniplay 可以用的來源：

| header | 網頁版的值 | omniplay 的來源 |
|---|---|---|
| `x-netflix.context.locales` | `zh-TW` | `Site::locale`（`/browse` 的 `geo.data.preferredLocale.id`，`src/msl.rs` 202 行） |
| `x-netflix.context.ui-flavor` | `akira` | 常數（omniplay 的 MSL 網址已經用 `clienttype=akira`） |
| `x-netflix.context.app-version` | `v9073379c` 等 | `Site::ui_version`。**[不確定]** 是否同一個值，swe 看 `/browse` 的假資料確認格式 |
| `x-netflix.context.hawkins-version` | `6.2.0` | 常數（2026-12-17 的網頁版） |
| `x-netflix.context.operation-name` | 沒有記值 | `SearchPageQueryResults` |
| `x-netflix.request.client.context` | JSON，只有 `appstate` | 值要補記（10.3 節） |
| `x-netflix.request.attempt` | 沒有記值 | `1`，重試時加 1 |
| `x-netflix.request.id`、`.toplevel.uuid` | 沒有記值 | 格式要補記（10.3 節） |
| `x-netflix.request.originating.url` | 沒有記值 | 形狀要補記（10.3 節） |
| `accept-language` | 瀏覽器的值 | 從 `Site::locale` 產生，例如 `zh-TW,zh;q=0.9`。**[不確定]** |

### 10.3 補記（qa，只開網頁版的搜尋，幾分鐘）

這些是網頁 App 的常數或格式，不是帳號資料。

1. `x-netflix.request.client.context` 的 `appstate` 的值。
2. `x-netflix.request.id` 與 `x-netflix.request.toplevel.uuid`：長度、字元種類（例如 32 個 16 進位字元、UUID）。不記值。
3. `x-netflix.request.originating.url`：把搜尋詞換成 `<詞>` 後的網址。
4. `x-netflix.context.operation-name` 與 `x-netflix.request.attempt` 的值。
5. 第 2 次記錄 O4 第 3 項時，把網頁測試瀏覽器的語言設成 `zh-TW`（例如 Chrome 的 `--lang=zh-TW`）。記錄「愛情」「love」回應前 10 個 `videoId` 是否和 O4 相同。用來判斷 `accept-language` 會不會影響順序。

### 10.4 修正交接單：DEF-NF-WEB-ORDER-SEARCH Redo（取代 9.9 節）

**Scope:** `src/catalog_gql.rs`（`headers` 與測試）。

**Steps:**

1. `catalog_gql::headers` 改成網頁版搜尋請求的 header（O4 第 1 項的 `requestWillBeSent` 19 個，加 `accept-language`、`origin`、`cookie`）。值照 10.2 節的表與 10.3 節的補記。
2. 移除網頁版沒有的 header：`x-netflix.nq.stack`、`x-netflix.request.client.user.guid`、`X-Netflix.browserVersion`、`X-Netflix.osName`、`X-Netflix.osVersion`、`X-Netflix.uiVersion`。設定檔由 cookie 決定（`src/catalog.rs` 1196 行的註解：GraphQL 用 `NETFLIXID` cookie，跟著 session 的設定檔）。
3. `sec-ch-ua*` 與 `sec-fetch-*`：照 omniplay 其他網頁請求的做法。沒有時不加，不另外宣告裝置資訊（決定 56）。
4. `session.id` 不改（每個程序 1 個）。
5. `SEARCH_MAX` 改成 48。選做。
6. 更新 `docs/catalog/api.md` 2.5 節的 header 清單。

**Acceptance Criteria:**

1. `cargo test`：header 名稱等於 O4 第 1 項（瀏覽器自動加的 `:authority` 等、`sec-*`、`content-length`、`accept-encoding`、`priority` 除外）。沒有 step 2 的 6 個 header。log 沒有 header 的值。
2. qa 帳號實測：「愛情」「love」各 3 輪，omniplay 3 輪的前 5 個 `videoId` 相同。
3. qa 帳號實測：和網頁版同一分鐘的**回應**前 5 個 `videoId` 相同，順序相同。網頁測試瀏覽器的語言照 10.3 節第 5 項的結果設定。
4. 第 3 項不符、第 2 項符合時：交 pm 依 9.10 節改驗收。

**一行試播：**

```
cargo test --release --lib catalog_gql
```

## 11. 補記 O5 的判讀（2026-12-17）

來源：`docs/qa/DEF-NF-WEB-ORDER-obs.md` 的「O5」。

### 11.1 10.4 節的 header 值

10.3 節第 1 到 4 項都有了。10.4 節的交接單可以派工，header 的值如下：

| header | 值 |
|---|---|
| `x-netflix.request.client.context` | `{"appstate":"foreground"}` |
| `x-netflix.request.id` | 每個請求新產生，32 個小寫 16 進位字元 |
| `x-netflix.request.toplevel.uuid` | 每次搜尋新產生，小寫 UUID |
| `x-netflix.request.originating.url` | `https://www.netflix.com/search?q=<詞>`，搜尋詞用網址編碼 |
| `x-netflix.context.operation-name` | `SearchPageQueryResults` |
| `x-netflix.request.attempt` | `1`。重試時照網頁版加 1 **[不確定]** |
| `x-netflix.context.locales` | `Site::locale` |
| `x-netflix.context.ui-flavor` | `akira` |
| `x-netflix.context.hawkins-version` | `6.2.0` |
| `x-netflix.context.app-version` | `Site::ui_version` **[不確定]** |
| `accept-language` | `en-US,en;q=0.9`（lead 決定，11.2 節） |

### 11.2 `accept-language`

- `--lang=zh-TW` 沒有生效，所以 10.3 節第 5 項不能判斷。lead 決定不重做。
- lead 決定：Redo 送 O4 觀察到的值 `en-US,en;q=0.9`，和驗收用的網頁測試瀏覽器相同。
- 這是 Chrome 預設語言的值，不宣告不同的裝置（決定 56）。

### 11.3 網頁版自己的順序也會變

- 「love」第 4、5 個：O4 第 1 次是 `81697769`、`80999068`。O4 第 3 次相反。O5 的 A、B 又和 O4 第 1 次相同。這 4 次都在 10 分鐘內，請求的值也相同。
- 「愛情」第 6、7 個：O5 的 A、B 對調，`accept-language` 相同。
- 結論：網頁版同一個請求，前 5 個的集合穩定，但順序在幾分鐘內會有相鄰 2 個對調。所以「同一分鐘前 5 個順序相同」的驗收，即使 omniplay 的請求完全相同，也可能因為服務的變動而失敗。

### 11.4 10.4 節的更新

10.4 節照下面的修改派工。

**Steps 第 1 步：** header 的值照 11.1 節的表。

**Acceptance Criteria 第 2、3 項：** 改照 REQ-MSV-010（`docs/requirements/multi-service.md` 109 行，eb6f65c）：

2. qa 帳號實測，omniplay 自己穩定：「愛情」「love」各搜尋 3 輪，前 5 個 `videoId` 相同，順序也相同。
3. qa 帳號實測，和網頁版比對：同一分鐘內在網頁版搜尋同一個詞。用回應的 `videoId` 比對前 5 個，至少 4 個相同，不比順序。順序是否相同照實記錄，不影響判定。

第 4 項（交 pm 改驗收）刪除，因為 REQ-MSV-010 已經改好。11.3 節是不比順序的另一個證據。

**Acceptance Criteria 第 1 項加：** `accept-language` 的值等於 `en-US,en;q=0.9`。`x-netflix.request.id` 是 32 個小寫 16 進位字元，2 個請求不同。`x-netflix.request.originating.url` 的搜尋詞有網址編碼。

### 11.5 O5 第 5 項重做的判讀

來源：`docs/qa/DEF-NF-WEB-ORDER-obs.md` 的「5 重做」（qa bb1cfc9）。

- `accept-language` 改成 `zh-TW` 在前後，2 個詞的前 10 個 `videoId` 都不變。所以 `accept-language` 不影響順序。
- 11.2 節 lead 的決定不用改。Redo 照樣送 `en-US,en;q=0.9`。
- 重做那次的 `app-version` 是另一個值（`vc25d258c`），結果仍然相同。這再次證實 `app-version` 不影響順序。
- 剩下可能影響順序的 header 是 `x-netflix.context.locales` 與 `x-netflix.request.client.context`。10.4 節照 11.1 節的表送出，不用再觀察。

## 12. Redo 驗收的判讀（2026-12-17）

來源：`docs/qa/DEF-NF-WEB-ORDER-SEARCH.md` 的「Redo」段（`b60c2ee`）。

- **根因確定：** 差異是 header。本文和 O3 相同（9.2 節），`session.id` 不是原因（10.1 節）。改成 11.1 節的 header 後，omniplay 3 輪穩定，前 5 個和網頁版相同，順序也相同。
- 改前 3 輪中 1 輪不同。這次的請求也是每個程序 1 個新的 `session.id`，3 輪仍相同。所以 9.4 節「`session.id` 分組」的推測不成立。
- 第 2 輪「love」第 7 到 10 個不同。這和 11.3 節網頁版自己相鄰對調的現象相同，不在驗收範圍（只比前 5 個）。
- 48 筆：10.4 節第 5 步（選做）已經做了。
- **還沒有處理的項目：** 網頁版「love」的畫面不顯示回應第 2 個（`81365135`），omniplay 會顯示。原因不確定（10.2 節）。不影響 REQ-MSV-010。要不要另外查，由 pm 與 lead 決定。
- 本缺陷的 triage 到此結束。
