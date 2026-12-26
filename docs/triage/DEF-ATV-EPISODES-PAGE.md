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
- 分頁的欄位名稱（例如 `data.nextToken`）沒有觀察過。[待觀察]

## 4. 修正

### 4.1 做法：照回應的下一頁欄位讀完全部

1. `AppleCatalog::show`：送第 1 次請求後，看回應有沒有下一頁的值。有就帶它再送 1 次，直到沒有下一頁為止。
2. 下一頁的欄位名稱與參數名稱照第 5 節的觀察決定。觀察前不猜名稱。
3. 上限：
   - 最多 30 頁（目前最多 50 集，1 頁 6 集要 9 頁）。
   - 同一個下一頁的值出現 2 次時停止。
   - 1 頁沒有新的集時停止。
4. 合併：照集的 `id` 去掉重複。再照（季、集）排序，因為第 3.2 節顯示順序不一定從第 1 集開始。
5. `playables` 也照每一頁合併（`found`）。
6. 停在上限時，照目前讀到的顯示，不當成錯誤。log 寫 `stopped=limit`。

### 4.2 log

- 改成 `[appletv] show seasons=<n> episodes=<列出>/<總數> playable=<n> pages=<n> stopped=<end|limit|repeat|empty>`。
- 第 1 頁的 `data` 只記 key 名稱 1 次：`[appletv] episodes data keys=<名稱,…>`。不記值。合併後，qa 用這一行確認欄位和觀察的相同。

### 4.3 不改的部分

- 不改用 HTML 的 `serialized-server-data`。電影頁的 HTML 也還有 `playables=0` 的問題（#1036），先用 API 的分頁。
- `episodes` 仍回 `next: None`：全部的集在 `show` 已經讀完。

### 4.4 同檔

- `src/appletv_catalog.rs` 現在有 PR #1116（APPLETV-SEARCH）在改。照決定 192，pm 排在 #1116 之後，或從它的分支開工。

## 5. 先要觀察的事（qa，不用租約）

- 測試瀏覽器 9339，不加 `--play`，不播放。
- 在 `umc.cmc.6wsi780s` 的劇頁上，從別的頁面點進去（頁內換頁），讓網頁版送 `uts/v3/shows/<id>/episodes`。做法和 APPLETV-OBS7 的 A 相同。
- 記這幾項（只記名稱、數量與值的形式，不記內容）：
  1. 這個 API 送出的查詢參數名稱。
  2. 回應 `data` 的 key 名稱。
  3. 每次回應的 `data.episodes` 數量。
  4. 網頁版有沒有送第 2 次以上的請求，第 2 次多了哪個參數，它的值是什麼形式（例如 `數字:數字`）。
  5. 回應裡哪個欄位的值和第 4 項的參數值相同。
- 網頁版只在捲動集清單時送下一頁的話，記下捲動後的請求。
- 結果寫在 `docs/qa/APPLETV-OBS10.md`。

## 6. 測試（`cargo test`，假的 HTTP 伺服器）

1. 3 頁的回應：依序是 6 集、6 集、2 集。只有最後 1 頁沒有下一頁的值。
   - 結果：列出 14 集，送 3 次請求，`pages=3 stopped=end`。
2. 下一頁的值重複：送 2 次後停止，`stopped=repeat`。
3. 第 2 頁沒有新的集：停止，`stopped=empty`，不重複列出。
4. 第 1 頁跨 2 季、順序不是從第 1 集開始：結果照（季、集）排序。
5. 每頁的 `playables` 都收進來：每集都能播放。
6. log 沒有網址的查詢值與下一頁的值。

## 7. 驗收（qa，合併後，不用租約）

- 開第 2 節的 6 部劇。每部 `episodes=<列出>/<總數>` 的列出數等於總數。
- `6wsi780s` 第 1 季的頁面是 10 集，`2yhce9h1` 第 1 季是 8 集。
- 不播放。

## 8. 順序

1. qa 先做第 5 節的觀察（APPLETV-OBS10）。
2. pm 依結果開 issue。Scope：`src/appletv_catalog.rs`、`src/appletv_catalog/tests.rs`。
3. 排在 PR #1116 之後（第 4.4 節）。
