# UX-MERGED-DATA：整合介面的 3 個排序資料缺口

- 日期：2026-12-24
- 交接單：`wt/lead-build/triage-merged-ui-data.md`（來源：UX-MOCKUP-MERGED，PR #609，issue #608）
- 範圍：只讀程式（main `a77feab9`）、qa 觀察紀錄、`docs/catalog/`、`docs/disney/`、`docs/triage/`、已下載的 Disney+ 網頁版公開 JS（`App`、`js-client-sdk`、`SearchPage`）、Kodi 參考實作的 `endpoints.py`。沒有用帳號，沒有送請求，沒有播放，沒有讀登入資料。
- 本機沒有 Netflix 網頁版的 JS。Netflix 的部分只依程式與 qa 觀察紀錄。

## 1. 結論

| 項目 | Netflix | Disney+ | 判定 |
|---|---|---|---|
| 1. 繼續觀看的最後觀看時間 | 讀得到的欄位沒有時間（2.1 節） | 目錄回應沒有時間。只有播放請求的回應有（2.2 節） | **要觀察**：列表順序可能可以代替，要確認是不是「最近觀看在前」（觀察 O1）。Netflix 另有觀看紀錄端點可查（觀察 O2） |
| 2. 我的片單的加入時間 | 只有 boolean `isInPlaylist`（3.1 節） | 只有 boolean `inWatchlist`（3.2 節） | **要觀察**：列表順序可能可以代替，要確認是不是加入順序（觀察 O3） |
| 3. 跨服務搜尋的相關度 | 回應沒有分數，只有順序（4.1 節） | 回應沒有分數，只有順序（4.2 節） | **不可行**。替代排法見 4.3 節 |

- 交接單補充的前提「繼續觀看列表是最近觀看在前」：現在**不能確定**。omniplay 和 Disney+ 網頁版都不重排，照服務給的順序顯示（2.1、2.2 節）。服務的排法沒有文件，要用 O1 確認。
- 補充提到的「omniplay 播過的片用本機最後播放時間排前面」：omniplay 現在**沒有**本機播放紀錄（2.3 節）。要做就要新增 1 個本機檔，只涵蓋在 omniplay 播的片。

## 2. 第 1 項：最後觀看時間

### 2.1 Netflix

| 來源 | 讀得到的進度欄位 | 證據 |
|---|---|---|
| Falcor `videos` | `bookmarkPosition`（秒，-1 表示沒有進度）、`watched` | `src/catalog.rs` 56、59 行（`ITEM_FIELDS`、`EPISODE_FIELDS`），1374、1470 行、`docs/catalog/api.md` 434、488 行 |
| GraphQL `Movie` | `bookmark`，只有 `position` | `docs/qa/NF-OBS-TG139.md` 74 行、`docs/qa/NF-OBS-LINKS.md` 49 行 |
| GraphQL `Episode` | `bookmark`、`watchStatus` | `docs/qa/NF-OBS-12E16.md` 33 行（集節點全部的鍵）、`src/catalog.rs` 2689 行 |
| GraphQL `Show` | 沒有 `bookmark`，只有 `currentEpisode` | `docs/qa/NF-OBS-TG139.md` 73 行 |

- 上面的全部鍵名中，沒有日期或時間的鍵。集節點沒有日期時間欄位，qa 已經記錄（`docs/qa/NF-OBS-12E16.md` 30 行）。
- 「繼續觀看」排的順序：omniplay 照 `sections.edges` 的順序，不重排（`docs/triage/DEF-NF-PINOT-ORDER.md` 第 2 節、`src/catalog_pinot.rs` 616 行只用來認出這一排）。
- 觀看紀錄端點：`/api/shakti/mre/viewingactivity`。參考實作有列出這個端點，但已停用（`docs/catalog/api.md` 665 行、Kodi `session/endpoints.py` 140～145 行）。回應有沒有每部片的日期，程式和紀錄都查不到。這是新的請求種類，要先觀察網頁版的「觀看紀錄」頁（O2）。**[不確定]**

### 2.2 Disney+

| 來源 | 欄位 | 證據 |
|---|---|---|
| `getSet`（繼續觀看，`CONTINUE_WATCHING_SET`） | `personalization.userState.progress`：`progressPercentage`、`secondsRemaining`。沒有時間 | `src/disney_catalog.rs` 54、711、1084、1116 行、`docs/qa/NF-OBS-BATCH2.md` 102 行、`docs/disney/research-progress.md` 77 行 |
| `getUserState` | `entityStates.<pid>.progress`，欄位同上 | `docs/disney/research-progress.md` 57～63 行 |
| `mediaPayload`（播放請求） | `playhead`：`position`、`status`、`last_modified` | `docs/qa/NF-OBS-BATCH2.md` 100 行、網頁版 `js-client-sdk` 位移 338022（`parseMediaPlayhead` 把 `last_updated` 或 `last_modified` 轉成 `lastUpdated`） |

- `last_modified` 只在播放請求的回應中。為了排序對每部片送播放請求不可行：每次都會開播放工作階段。
- 網頁版的「繼續觀看」排：`App` 照 `set` 的樣式 `continue_watching` 畫卡片（位移 454400、455818），沒有排序。`App` 中 9 個 `.sort(` 都不是排片：設定鍵、事件優先順序、節目表時間、樣式名稱等（位移 66137、696691、950486、997574、1033082、1074016 等）。
- 所以網頁版顯示的順序就是服務給的順序。這個順序是不是最近觀看在前，要用 O1 確認。

### 2.3 本機播放紀錄

- `rg -i 'history|last_played|played_at|recent' src` 只找到字幕快取、海報快取的「最近使用」，沒有播放紀錄。
- catalog 快取只存 id、title、poster、rank、fetched（交接單補充）。
- 用本機時間排序要新增：播放開始或結束時，寫入「服務、片 id、時間」。限制：在網頁版或電視上看的片沒有紀錄，所以只能用來把「omniplay 播過的片」排前面，其他片仍照服務的順序。

## 3. 第 2 項：我的片單的加入時間

### 3.1 Netflix

- 片單狀態只有 boolean：`isInPlaylist`、`queue.value.inQueue`、`myListState`（`docs/qa/R-UXDATA-obs.md` 77、84 行、`docs/qa/NF-OBS-BATCH1.md` 127 行、`docs/qa/UX-DETAIL-SIMILAR.md` 112 行）。
- 加入、移除的回應（`AddToPlaylist`、`RemoveFromPlaylist`）也只有 `isInPlaylist`，沒有時間（`docs/qa/NF-OBS-12E16.md` 88 行）。
- omniplay 用首頁中 `context` 為 `queue` 的排當我的片單，片的順序和首頁相同（`src/catalog.rs` 1925～1936 行、`docs/catalog/api.md` 923 行）。
- 這個順序是加入順序，還是服務的推薦順序：程式查不到。**[不確定]**

### 3.2 Disney+

- 片單狀態只有 boolean `personalization.userState.inWatchlist`（`src/disney_catalog.rs` 1781、1796 行的測試資料）。網頁版用 `modifySaves` 動作切換（`App` 位移 839967），回應只有新的狀態（`App` 位移 558794 的 `isInWatchlist:i.targetState`）。
- 我的片單頁是 `getDeeplink`（`refId=watchlist`）加 `getPage`（`src/disney_catalog.rs` 660～665 行）。
- 公開 JS 中沒有 `dateAdded`、`addedAt`、`addedDate`、`watchlistedAt`、`sortBy`、`sortOrder`。網頁版沒有排序選項，照服務的順序顯示。
- 順序是不是加入順序：要用 O3 確認。**[不確定]**

## 4. 第 3 項：跨服務搜尋的相關度

### 4.1 Netflix

- omniplay 讀 `SearchPageQueryResults` 的 `PinotGallerySection` 區塊，照回應順序取片 id（`src/catalog_gql.rs` 737～756 行）。程式沒有讀任何分數欄位。
- qa 記錄的是請求的變數，沒有記回應中實體的鍵（`docs/qa/DEF-NF-WEB-ORDER-obs.md` O2、O3）。

### 4.2 Disney+

- omniplay 讀 `search` 回應的 `data.page.containers[0]`，照順序取片（`src/disney_catalog.rs` 803～811 行、`docs/disney/research.md` 405 行）。
- 公開 JS（`App`、`SearchPage`）中沒有 `relevance`、`searchScore`、`"score"`。`score:` 只出現在播放器與記錄用的 JS（`dwp`、`datadog` 等），和搜尋無關。

### 4.3 判定與替代排法

- **不可行。** 2 個服務都只給排好的順序，沒有分數。就算以後找到分數，2 個服務的搜尋引擎不同，分數的尺度也不能互相比較。
- 不用分數的替代排法（都不用新請求）：
  1. 輪流排：N1、D1、N2、D2……。一邊用完後，接另一邊剩下的。示意稿現在用這個。
  2. 依服務分段：先 Netflix 的全部，再 Disney+ 的全部。服務順序可以照首頁的服務順序。
  3. 片名完全相同的先排：omniplay 自己比對搜尋詞和片名（忽略大小寫與空白）。完全相同的排最前面，其他照第 1 種輪流排。這是本機規則，不是服務的分數。
- 建議用第 1 種。第 3 種可以之後再加，不影響資料來源。

## 5. 觀察清單（交 lead 排進 qa 租約）

全部只記鍵名、型別、位置（第幾張），不記片名、id 的值與帳號資料。

| 編號 | 服務 | 做法 | 要記錄什麼 | 判定 |
|---|---|---|---|---|
| O1 | Netflix、Disney+ | 1. 開網頁版首頁，記下「繼續觀看」排的張數與順序（只在記憶體比較）。2. 在網頁版播放這一排**最後 1 張**約 30 秒。片要選看完或還沒開始的（會改帳號的書籤）。3. 重新整理首頁。 | 這部片在排中的新位置（第幾張）。其他片的相對順序有沒有變。這一排回應的項目有沒有日期時間類的鍵（只記鍵名） | 移到第 1 張：列表順序可以代替最後觀看時間。沒有移動：判定不可行，用交錯排 |
| O2 | Netflix | 開網頁版帳號的「觀看紀錄」頁，不播放 | 請求的路徑與方法。回應每個項目的鍵名與型別，有沒有日期欄位。1 頁幾筆 | 有日期：可以用這個請求排序（新的請求種類，要 lead 決定）。沒有：Netflix 只能靠 O1 |
| O3 | Netflix、Disney+ | 1. 記下我的片單的張數與順序。2. 加入 1 部原本不在片單的片。3. 重新整理，記下新片的位置。4. 移除這部片 | 新片在第 1 張、最後 1 張或中間。Netflix 的 `queue` 排和網頁版「我的片單」頁的順序是否相同 | 在第 1 張或最後 1 張且每次相同：列表順序可以代替加入時間。在中間：判定不可行 |
| O4 | Netflix、Disney+ | 搜尋 1 個常見的詞 | Netflix `SearchPageQueryResults` 回應中實體與 `edges` 的鍵名。Disney+ `search` 回應 `containers[0].items[]` 的鍵名。有沒有數值型、名稱像分數的鍵 | 只補證據。第 3 項的判定不變（尺度不能比較） |

- O1 與 O3 會改帳號資料（書籤、片單）。O3 做完要移除，照 REQ-UX-007 的規則。

## 6. 給 lead 的建議

- 第 1、2 項先照示意稿的交錯排做。O1、O3 的結果出來後，「列表順序可以代替」成立時，交錯排就已經保留各服務的時間順序，只是 2 邊之間沒有比較。
- 要讓 2 邊之間也依時間排，只有 2 條路：
  - O2 的 Netflix 觀看紀錄端點。Disney+ 沒有對應的目錄欄位。
  - 新增本機播放紀錄（2.3 節）。2 條都要新任務。
- 第 3 項定為交錯排，不用再查。
