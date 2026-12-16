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
