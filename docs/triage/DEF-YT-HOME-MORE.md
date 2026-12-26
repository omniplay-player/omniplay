# DEF-YT-HOME-MORE：YouTube 首頁第 4 次續載只有 2 張卡後不再載入

triage，2026-12-26。來源：lead 交接單 `def-yt-home-more.md`（使用者，v0.20.2，已登入）。這次只讀程式，加上 1 個離線的小程式。沒有送 YouTube 的請求。

## 結論

- 根因（已確認）：`src/youtube_catalog.rs` 的 `last_token` 取錯 token。第 1 頁之後的續載，用的不是首頁格子的 continuation，而是分類標籤列最後 1 個標籤的 continuation。qa 的 `docs/qa/Y-HOME-CHIPS-OBS.md` 第 4 節確認了回應的結構，見「qa 觀察後的確認」。
- 機制：
  - `last_token` 走訪整個回應，取「最後 1 個」`continuationCommand.token`。
  - omniplay 的 `serde_json` 沒有開 `preserve_order`（`Cargo.lock` 的 `serde_json` 沒有 `indexmap`）。物件的鍵依字母順序走訪，不是依回應裡的順序。
  - 首頁的 `richGridRenderer` 有 `contents`（卡片，最後是格子的 `continuationItemRenderer`）與 `header`（`feedFilterChipBarRenderer`）。`header` 排在 `contents` 後面，所以最後找到的是標籤的 token。
  - 「All」以外的每個 `chipCloudChipRenderer` 都有 `navigationEndpoint.continuationCommand`（qa 記錄：18 個標籤中 17 個）。
- 結果：第 2 頁起載的是最後 1 個標籤的內容。這個內容會結束，網頁版的「全部」不會。第 4 次的回應只有 2 張影片卡，也沒有 continuation，`next` 變成 None，之後不再送 `more=true`。
- 第 2 個問題：`next` 是 None 時，格子下方沒有結束的提示，只留空白。

## 證據

### `next` 什麼時候是 None

- `youtube_catalog.rs` 的 `cards_page` 呼叫 `cards_of(…, last_token(&root))`。回應裡沒有任何 `continuationCommand.token` 時，`next` 是 None。
- `browse_youtube.rs` 的續載回覆（`Data::Page(p) if r.more`）：
  - `s.next = if p.cards.is_empty() { None } else { p.next }`。
  - 卡片 0 張時，就算有 token 也停止。
  - 這次是 2 張，不是 0 張，所以 `next` 來自回應本身：第 4 次的回應沒有任何 `continuationCommand`。
- `browse_youtube.rs` 送續載的條件：`s.load == Ready && s.next.is_some() && !s.more && !s.more_failed`，而且捲到格子底部附近。使用者捲到底（scroll≈3396），沒有送請求，表示 `next` 是 None。

### `serde_json` 的走訪順序

用 omniplay 的 `last_token` 原樣與同版本 `serde_json`（1.0.157，預設功能），測試 1 個假的首頁回應。回應裡依序是 `header`（3 個標籤，第 1 個沒有 token，另 2 個是 `CHIP_A`、`CHIP_LAST`），然後是 `contents`（1 張卡與格子的 token `GRID_NEXT`）。

```
last_token = Some("CHIP_LAST")
```

正確的值是 `GRID_NEXT`。

### 為什麼測試沒有發現

- `youtube_catalog.rs` 測試的 `grid()` 假回應只有 `richGridRenderer.contents`，沒有 `header`。
- 程式的註解寫 `collect`、`find_all` 是「document order」，實際上物件內是字母順序。只有陣列保留順序。

### 現有的 log 不夠判斷

- `log_shape` 只數 `contents` 下面的 renderer。續載的回應沒有 `contents`，只有 `onResponseReceivedActions`。所以續載的 `reply renderers=[]` 是空的，看不出結構。
- 續載的回覆行 `youtube reply page=home more=true cards=N` 沒有寫 `next`。第 1 頁的回覆行有 `next=`。

## 可能取錯或漏掉 continuation 的 JSON 路徑

| 路徑 | 現在的行為 | 狀態 |
|---|---|---|
| `richGridRenderer.header.feedFilterChipBarRenderer.contents[].chipCloudChipRenderer.navigationEndpoint.continuationCommand` | 首頁第 1 頁取到這個（字母順序在 `contents` 之後） | 根因，qa 確認有 17 個 |
| 標籤換頁的回應：`onResponseReceivedActions[]` 只有 1 個 `reloadContinuationItemsCommand`（格子），沒有新的標籤列 | 取到格子的 token，或沒有 token | qa 確認，不會再取到標籤的 token |
| `continuationItemRenderer.continuationEndpoint.commandExecutorCommand.commands[].continuationCommand` | 走訪找得到 | 不會漏 |
| 舊格式 `continuations[].nextContinuationData.continuation` | 找不到 | 目前的網頁版不常用，[待觀察] |
| 搜尋：頂層 `header.searchHeaderRenderer.chipBar.chipCloudRenderer.chips[].chipCloudChipRenderer.navigationEndpoint.continuationCommand`（5 個） | 頂層的 `header` 在 `contents` 之後，第 1 頁取到最後 1 個搜尋標籤的 token | qa 確認，搜尋也受影響 |
| 訂閱：整個回應只有 1 個 `continuationCommand`，在 `richGridRenderer.contents[].continuationItemRenderer` | 取到格子的 token | qa 確認，不受影響 |
| 播放頁的相關影片：只走訪 `secondaryResults`，標籤在 `results` 陣列的第 1 項 | 陣列保留順序，取到最後的 `continuationItemRenderer` | 不受影響 |

程式沒有頻道頁（`Sec` 只有 Home、Subs、Playlists、Playlist、Search）。頻道的續載這次沒有對象。

## qa 觀察後的確認（`docs/qa/Y-HOME-CHIPS-OBS.md` 第 4 節）

- 首頁第 1 個回應：整個回應有 18 個 `continuationCommand`。格子的 `continuationItemRenderer` 有 1 個，在 `richGridRenderer.contents` 的最後 1 項。標籤列 `header.feedFilterChipBarRenderer` 有 17 個。`last_token` 依字母順序在 `contents` 之後走訪 `header`，取到第 17 個標籤的 token。根因確認。
- 標籤的內容會結束：qa 點第 2 個標籤，第 1 次回應有格子的 token，第 2 次回應有 `richItemRenderer` 14 個、`richSectionRenderer` 3 個，沒有 `continuationCommand`。這和使用者第 4 次的回應（2 張卡，沒有 token）相同。
- 網頁版往下捲的 3 次續載：每次只有 1 個 `continuationCommand`，在 `appendContinuationItemsAction.continuationItems` 最後的 `continuationItemRenderer`。有 1 次多了 `adsControlFlowOpportunityReceivedCommand`，沒有 token。續載的回應沒有標籤列。所以只有第 1 頁取錯，之後的頁都跟著那個標籤的內容。
- 搜尋也受影響：頂層 `header.searchHeaderRenderer.chipBar` 有 5 個搜尋標籤帶 token，`header` 在 `contents` 之後。第 1 頁搜尋結果的續載取到最後 1 個搜尋標籤的 token，不是結果清單的 token。
- 訂閱不受影響：只有 1 個 token，在格子裡。
- 網頁版的第 1 個回應在 `ytInitialData` 裡。omniplay 送 `browse` 請求，回應的結構假設和 `ytInitialData` 相同 [推論]。
- 修正交接單第 1 點的規則對 3 種回應都取到正確的 token。規則是只取和卡片在同 1 個陣列裡的 `continuationItemRenderer`：
  - 首頁：`richGridRenderer.contents`。
  - 搜尋：`sectionListRenderer.contents`，和 `itemSectionRenderer` 在同 1 個陣列。
  - 續載：`continuationItems`。
- 測試的假回應照 qa 記錄的結構做：
  - 首頁：`richGridRenderer` 有 `header`，含 3 個標籤，第 1 個沒有 token。
  - 搜尋：頂層 `header.searchHeaderRenderer.chipBar` 有 2 個標籤 token。
  - 修正前 2 個測試都失敗。

## 修正交接單（交 lead，技術段落由 lead 定）

建議的任務 ID：DEF-YT-HOME-MORE。主要檔案：`src/youtube_catalog.rs`、`src/browse_youtube.rs`。

### 1. 取格子的 token，不取標籤的 token（`youtube_catalog.rs`）

- 新的規則：token 只從 `continuationItemRenderer` 取，而且這個 `continuationItemRenderer` 要和卡片在同 1 個陣列。卡片指 `richItemRenderer`、`itemSectionRenderer`、`playlistVideoRenderer`、`videoRenderer` 等現有的卡片 renderer。
- 陣列是 `contents` 或 `continuationItems`。陣列保留順序，所以結果和鍵的順序無關。
- 不從 `chipCloudChipRenderer`、`feedFilterChipBarRenderer`、`subMenu` 下面取 token。
- 有多個符合的陣列時，取卡片最多的那個陣列的 token。
- `cards_page` 與 `watch_of` 的推薦影片（`secondaryResults`）都改用這個函式。留言的 `comment_token_of` 已經限定在 `continuationItemRenderer`，不用改。
- 改掉 `collect` 與 `find_all` 註解的「document order」，寫明物件內是字母順序。

### 2. 有 continuation 就繼續載（`browse_youtube.rs`）

- `s.next = if p.cards.is_empty() { None } else { p.next }` 改成：回應有 token 就保留 `next`，卡片 0 張也繼續。
- 防止無限迴圈：token 和上一個相同時停止，或連續 3 頁 0 張卡時停止。停止時記 1 行 log，寫明原因。
- 搜尋、訂閱、播放清單都經過同 1 個續載回覆的分支，一起套用。

### 3. 沒有更多時顯示提示（`browse_youtube.rs`）

- `s.next` 是 None、卡片不是 0 張、沒有正在載入時，在格子下方顯示 1 行「沒有更多影片」，不留空白。
- 搜尋、訂閱、播放清單使用同 1 個條件。
- 文字的位置與樣式交 designer，或照現有的「沒有結果」樣式。

### 4. log（不記 token 與內容）

- 續載的回覆行加 `next=<true|false>`，和第 1 頁的回覆行相同。
- `log_shape` 在沒有 `contents` 時改數 `onResponseReceivedActions` 下面的 renderer。另外記動作的名稱（`appendContinuationItemsAction` 或 `reloadContinuationItemsCommand`）與個數。
- 記 token 的來源種類，例如 `next_from=grid` 或 `next_from=none`，不記值。

### 5. 測試（`cargo test`，只用假回應）

- 首頁假回應的 `richGridRenderer` 有 `header`（2 個標籤帶 token）與 `contents`（卡片加格子的 token）：`next` 是格子的 token。修正前這個測試失敗，結果是最後 1 個標籤的 token。
- 標籤列換頁的續載回應（2 個 `reloadContinuationItemsCommand`，標籤列的動作排在後面）：`next` 是格子的 token。
- 續載回應 0 張卡但有 token：繼續送下一頁。token 重複時停止。
- 最後 1 頁沒有 token：格子下方有「沒有更多影片」，log 有 `next=false`。

## 要 qa 記錄的項目（已完成，結果在 `docs/qa/Y-HOME-CHIPS-OBS.md` 第 4 節）

用來確認上面的 [待觀察] 項目。只記 renderer 名稱、路徑、個數與布林值，不記 token、continuation 的值、cookie、標題與頻道名稱。可以和 Y-HOME-CHIPS-OBS 一起做。

1. 已登入的首頁第 1 個 `browse` 回應：
   - `richGridRenderer` 的直接子鍵名稱。
   - 有沒有 `header.feedFilterChipBarRenderer`，有幾個 `chipCloudChipRenderer`，其中幾個有 `navigationEndpoint.continuationCommand`。
   - `richGridRenderer.contents` 最後 1 項是不是 `continuationItemRenderer`。
   - 整個回應裡 `continuationCommand` 的個數，以及每個所在的路徑（只記鍵名，陣列寫 `[]`）。
2. 網頁版往下捲的續載回應，記 3 次：
   - `onResponseReceivedActions` 的動作名稱與順序。
   - 各動作的 `targetId`，這是固定的名稱，不是 token。
   - `continuationItems` 的 renderer 名稱與個數，最後 1 項是不是 `continuationItemRenderer`。
3. 點 1 個標籤時的回應：同第 2 項。
4. 搜尋與訂閱的第 1 個回應：`continuationCommand` 的個數與路徑，同第 1 項的寫法。

不派 qa 也可以修：第 1 點的規則不需要知道標籤的確切結構，只依「和卡片在同 1 個陣列」判斷。
