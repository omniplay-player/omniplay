# DEF-ATV-EPISODES-PAGE：Apple TV 詳細頁列出的集比總數少

triage，2026-12-27。來源：qa 在 #1044（APPLETV-DETAIL）驗收時交 triage，紀錄在 `docs/qa/APPLETV-DETAIL.md` 第 1～3 節（commit `e93aafb4`）。

## 1. 範圍與限制

- 只讀程式與 qa 的紀錄。程式版本：main `4b45c988`。
- 不送 Apple TV 的請求，不讀登入資料，不播放。
- 這不是決定 259 的高風險項目：只改目錄的讀取，不改 license、登入狀態與身分欄位。交接單交 pm，副本給 lead。

## 2. 現象

| 片子（前 16 字元） | log | 網頁版的集數 |
|---|---|---|
| `umc.cmc.6wsi780s` | `seasons=5 episodes=6/50` | 50（每季 10） |
| `umc.cmc.1zzly0va` | `seasons=1 episodes=6/10` | 10 |
| `umc.cmc.2yhce9h1` | `seasons=2 episodes=11/16` | 16（每季 8） |
| `umc.cmc.62l8x0ix` | `seasons=2 episodes=6/20` | 20（每季 10） |
| `umc.cmc.5h5mr0sh` | `seasons=1 episodes=6/8` | 沒有查 |
| `umc.cmc.4v3f5ood` | `seasons=1 episodes=4/4` | 沒有查 |

- 季數與總數都和網頁版相同。只有列出的集比較少。
- 第 1 季的頁面：`6wsi780s` 列出 6 集（網頁版 10 集），`2yhce9h1` 列出 5 集（網頁版 8 集）。

## 3. 根因

### 3.1 程式只送 1 次請求

- `AppleCatalog::show`（`src/appletv_catalog.rs` 245～258 行）只送 1 次 `uts/v3/shows/<id>/episodes`，參數只有 `includeSeasonSummary=true`。
- `show`（463 行）只讀這 1 份回應的 `data.episodes`。程式不看回應有沒有下一頁，也沒有分頁的參數。
- 總數來自 `data.seasonSummaries[].episodeCount`，所以總數正確。
- `episodes`（591 行）從記憶體裡的這份清單篩出 1 季，回 `next: None`。選片畫面不會再要下一頁。
- 模組開頭的說明（17～20 行）寫明：這個回應只觀察過 `data.playables` 與參數名稱，其他欄位名稱要 qa 確認。分頁的欄位沒有觀察過。

### 3.2 回應有分頁

- 列出的數量大多是 6，和總數無關（8、10、50 都是 6）。這表示服務每次回固定數量，不是程式的篩選少讀了。
- `2yhce9h1` 列出 11 集，第 1 季 5 集，所以第 2 季也有 6 集。回應跨了 2 季，不是只回第 1 季的前幾集。[推論]
- 網頁版直接開劇頁時，不送這個請求，資料在 HTML 的 `serialized-server-data`，集的 shelf 有全部的集（qa 第 2.1 節）。所以 HTML 這條路沒有分頁的問題，但格式和 API 不同。
- 分頁的方式見第 4.1 節（APPLETV-OBS10）：回應沒有下一頁的欄位，網頁版自己算 `nextToken`。

## 4. 修正（2026-12-27 依 APPLETV-OBS10 改寫）

### 4.1 網頁版的做法（OBS10）

- 第 1 次：和程式現在的請求相同，`includeSeasonSummary=true`。回應有 `seasonSummaries`、`selectedEpisodeIndex`、`totalEpisodeCount`，`episodes` 只有 6 集。
- 之後每次讀 10 集：`nextToken=<起點>:<數量>`，依序是 `0:10`、`10:10`、…、`40:10`。
- 回應沒有下一頁的欄位。網頁版自己算 `nextToken`。[推論] 它用 `totalEpisodeCount` 決定讀到哪裡。
- 第 2 次以後的參數和第 1 次不同：
  - 多了 `nextToken`，與 `selectedSeasonEpisodesOnly=false`。
  - `includeSeasonSummary` 改成 `false`。
  - 少了 `ctx_agid` 與 `ctx_brand`。程式的 `show` 本來就不送這 2 個。
- 第 2 次以後的回應沒有 `seasonSummaries` 與 `selectedEpisodeIndex`。
- `0:10` 從第 1 集讀起，所以和第 1 次的 6 集重複。

### 4.2 做法：照網頁版送同一種請求（決定 74）

1. 第 1 次請求不改：照現在的參數送，讀 `seasonSummaries`、`episodes`、`playables`、`totalEpisodeCount`。
2. 第 1 次的 `episodes` 數量已經等於 `totalEpisodeCount` 時，不送下一頁（例如 4/4 那部劇）。
3. 否則從 `start = 0` 開始，每次送 1 個請求：
   - 參數：第 1 次的共用參數，加 `nextToken=<start>:10`、`selectedSeasonEpisodesOnly=false`、`includeSeasonSummary=false`。
   - 每頁 10 集，和網頁版相同。不用更大的數量。
   - 送完後 `start` 加 10。
4. 停止的條件，任何 1 個成立就停止：
   - `start` 大於或等於 `totalEpisodeCount`（`stopped=end`）。
   - 這一頁的 `episodes` 是 0 集（`stopped=empty`）。
   - 已經送了 30 頁，也就是 300 集（`stopped=limit`）。
   - 這一頁的請求失敗或回應不能解析（`stopped=error`）。
   - 不停止的情形：一頁的集全部和已讀的重複時，不停止，繼續讀下一頁。第 1 次的集可能在中間（例如 `2yhce9h1`），只看重複會太早停止。結束只靠 `start` 與總數。
5. 第 1 次的回應沒有 `totalEpisodeCount` 時，不送下一頁，照現在的做法顯示，log 寫 `stopped=no_total`。不從 `seasonSummaries` 推算總數。
6. 合併：
   - 照集的 `id` 去掉重複，先讀到的留下。
   - 每頁的 `playables` 都收進來（現在的 `episode_playable`）。
   - 最後照（季、集）排序。第 1 次的 6 集不一定從第 1 集開始（`2yhce9h1` 跨 2 季）。
7. 季清單與每季集數（2026-12-27 依 PR #1123 的 review 修改）：
   - 季清單是第 1 次回應的 `seasonSummaries`，加上讀到的集的季號。和 main 現在的做法相同。季號不在 `seasonSummaries` 裡的集也要打得開。
   - 每季集數：`seasonSummaries` 有這一季時用它的 `episodeCount`，沒有時用讀到的集數。
   - 之後的回應沒有 `seasonSummaries`，只用第 1 次的。
8. 停在 `limit`、`empty`、`error` 時，照已經讀到的集顯示，不把整個詳細頁當成錯誤。
9. 快取（2026-12-27 依 PR #1123 的 review 修改）：
   - `stopped=error` 時，結果不存進 `st.shows`。這次照讀到的集顯示，下次開詳細頁時重新讀。錯誤可能只是暫時的網路問題，存起來會留著不完整的清單，直到登入改變或重開程式。
   - `end`、`none`、`limit`、`empty`、`no_total` 照現在的做法存進快取。這些是服務回應的結果，重讀也一樣。
   - 讀到的 `playables` 照常收進來，`stopped=error` 時也一樣，已列出的集都能播放。
   - 開詳細頁時先用快取：存進快取的劇，再開詳細頁時不再送請求，直到登入改變或重開程式。播出中的劇有新的集時，同一次執行看不到。這和首頁的列相同（模組說明：列只留在記憶體，登入改變時丟掉）。第 6 節第 12 點的測試就是這個行為。
10. 依序送出：前 1 頁回來後，才送下 1 頁。網頁版在捲動時才送，程式在開詳細頁時一次讀完。頁數照總數算，50 集是 1 + 5 次。

### 4.3 log

- 改成 `[appletv] show seasons=<n> episodes=<列出>/<總數> playable=<n> pages=<n> stopped=<end|empty|limit|error|no_total|none>`。
  - `pages` 是全部的請求數，含第 1 次。
  - `none`：第 1 次就讀完，沒有送下一頁。
- 第 1 次回應的 `data` key 名稱記 1 次：`[appletv] episodes data keys=<名稱,…>`。不記值。合併後，qa 用這一行確認欄位和 OBS10 相同。
- 不記 `nextToken` 以外的參數值。`nextToken` 是 `數字:數字`，可以記在 `stopped=error` 那一行，方便找出是哪一頁。
- 下一頁失敗時，另印 1 行錯誤的種類：`[appletv] <錯誤>`，例如 `episodes: HTTP 500`。錯誤文字照 `CatalogError`，不含網址與查詢值。

### 4.4 不改的部分

- 不改用 HTML 的 `serialized-server-data`。電影頁的 HTML 也還有 `playables=0` 的問題（#1036）。
- `episodes`（591 行）仍回 `next: None`：全部的集在 `show` 已經讀完。

### 4.5 同檔

- `src/appletv_catalog.rs` 現在有 PR #1116（#1045 APPLETV-SEARCH）在改。照決定 192，排在它之後，或從它的分支開工。

## 5. 觀察（已完成）

- qa 已做 APPLETV-OBS10，結果在 `docs/qa/APPLETV-OBS10.md`。第 4.1 節照它的結果寫。
- 原本假設「回應有下一頁的欄位」，OBS10 顯示不成立，網頁版自己算 `nextToken`。

## 6. 測試（`cargo test`，假的 HTTP 伺服器）

1. 50 集的劇：
   - 第 1 次回 6 集，有 `totalEpisodeCount=50` 與 5 季的 `seasonSummaries`。
   - `nextToken=0:10`～`40:10` 各回 10 集。
   - 結果：列出 50 集，送 6 次請求，`pages=6 stopped=end`。
2. 下一頁的請求參數：
   - 有 `nextToken=<start>:10`、`selectedSeasonEpisodesOnly=false`、`includeSeasonSummary=false`。
   - 沒有 `ctx_agid`、`ctx_brand`。
   - 第 1 次的請求和現在相同。
3. 第 1 次已讀完（4 集，`totalEpisodeCount=4`）：只送 1 次，`pages=1 stopped=none`。
4. 第 1 次沒有 `totalEpisodeCount`：只送 1 次，`stopped=no_total`。
5. 某 1 頁回 0 集：停止，`stopped=empty`，已讀到的集照常顯示。
6. 30 集的劇，第 1 次回第 11～21 集（11 集）。`10:10` 那一頁全部重複。
   - 結果：繼續讀到結束，`stopped=end`，不重複列出。
7. 第 3 頁回 HTTP 500：停止，`stopped=error`，前 2 頁的集照常顯示，詳細頁不是錯誤。
8. 總數 400：送到 30 頁停止，`stopped=limit`。
9. 第 1 次的 6 集跨 2 季、不是從第 1 集開始：結果照（季、集）排序，沒有重複。
10. 每頁的 `playables` 都收進來：每集都能播放。
11. log 沒有網址的查詢值。`nextToken` 只在 `stopped=error` 那一行出現。
12. 第 3 頁回 HTTP 500 之後，再開同 1 部劇的詳細頁：重新送第 1 次請求（沒有存快取）。正常讀完的劇再開時，不送請求。
13. 1 集的季號是 6，`seasonSummaries` 只有第 1～5 季：季清單有第 6 季，集數是讀到的集數，這一集打得開。

## 7. 驗收（qa，合併後，不用租約）

- 開第 2 節的 6 部劇。每部 `episodes=<列出>/<總數>` 的列出數等於總數。
- `6wsi780s` 第 1 季的頁面是 10 集，`2yhce9h1` 第 1 季是 8 集。
- `6wsi780s` 的 log 是 `pages=6 stopped=end`，`4v3f5ood` 是 `pages=1 stopped=none`。
- 不播放。

## 8. 順序

1. pm 開 issue。Scope：`src/appletv_catalog.rs`、`src/appletv_catalog/tests.rs`。
2. 排在 PR #1116 之後（第 4.5 節）。
