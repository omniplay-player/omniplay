# DEF-YT-WATCH-CHANNEL：觀看頁的頻道名稱只從卡片帶過去

- 回報：pm（PR #1194 Y-SHORTS-SHELF 的 review 備註第 1 點），2026-12-29。
- 現象：Shorts 卡片沒有頻道名稱（REQ-YT-200 (b) 只有 5 個欄位）。用展開卡的「展開」開到觀看頁時，頻道列的名稱是空白。
- 結論：這是觀看頁的缺陷，不是 #1194 的問題。觀看頁的頻道名稱只用卡片的值，沒有讀 `next` 回應。卡片沒有名稱時，名稱就空白，頻道名稱的連結也不出現。
- 高風險：不屬於決定 259 的 8 項。pm 可以直接開任務。
- 依據的版本：main 79d59212。

## 1. 規格

- REQ-YT-066 (f)：頻道列有頭像、頻道名稱，名稱下面是訂閱數。
- REQ-YT-066 (j) 把頭像、訂閱數、訂閱狀態等列為 [待觀察]，回應沒有就不畫。頻道名稱不在這個清單。驗收 (7) 是「假回應沒有頭像與訂閱數：頻道列只有頻道名稱」。所以規格要求頻道列一定有名稱。
- REQ-YT-105：不為了這個欄位另送請求。觀看頁本來就送 `next`，從同一個回應讀名稱不多送請求。

## 2. 程式

- 畫頻道列：`src/browse_youtube_watch.rs` 第 1263 行，名稱用 `self.card.channel`。頭像、訂閱數、已訂閱標示都用 `self.meta`（`next` 回應），只有名稱用卡片。
- 頻道名稱的連結（REQ-YT-170）：同一個檔第 718～719 行。id 先用卡片的，沒有時用 `self.meta.channel_id`。但 `card.channel` 是空的就不出現連結。所以 Shorts 開的觀看頁也不能按名稱開頻道頁。
- 讀 `next` 回應：`src/youtube_catalog.rs` 第 1409～1456 行 `meta_of`。它讀 `videoSecondaryInfoRenderer.owner.videoOwnerRenderer`，取頭像、`subscriberCountText`、頻道 id。頻道 id 沒有 `navigationEndpoint` 時，改讀 `videoOwnerRenderer.title` 的 `runs` 的連結（第 1451 行）。程式已經讀到 `title`，只取了它的連結，沒有取文字。`WatchMeta`（第 120～141 行）沒有頻道名稱的欄位。
- 其他卡片沒有名稱的來源，觀看頁一樣空白：
  - Shorts 卡片（#1194 的 `YtCard`，`channel: String::new()`）。
  - 頻道頁的影片卡片（`src/youtube_catalog.rs` 第 283 行的註解：「the cards have no channel name」）。`src/browse_youtube.rs` 第 2188～2189 行用頻道頁的名稱補上，所以頻道頁沒有問題。
  - `browse --fake` 的播放清單項目（`src/browse_youtube.rs` 第 708 行），只影響假資料。

## 3. `next` 回應有沒有頻道名稱

- 程式第 1408 行的註解說，路徑照 2026-12-26 的未登入網頁版回應。第 1451 行讀 `videoOwnerRenderer.title.runs`，表示寫程式的人看過這個欄位。
- repo 裡沒有記錄真的回應裡這個欄位的觀察紀錄。`docs/qa/` 與 fixture 都沒有 `videoOwnerRenderer`。
- 我沒有送請求查。triage 不送服務的請求，所以這點列為驗收第 4 項，由 qa 確認。
- 判斷：程式已經依賴 `title.runs`，回應有名稱的可能性很高。照 REQ-YT-066 (j) 的原則，回應沒有時就不畫。所以先改程式也不會出錯。

## 4. 修正建議

1. `src/youtube_catalog.rs`：`WatchMeta` 加 `channel: Option<String>`。`meta_of` 讀 `videoOwnerRenderer.title` 的文字（`simpleText` 或 `runs` 的文字，用現有的 `text`）。空字串算沒有。
2. `src/browse_youtube_watch.rs`：
   - 頻道列的名稱：`card.channel` 不是空的時用它，空的時用 `meta.channel`。卡片有名稱時畫面不變。
   - 第 718～719 行的連結：名稱用同一個規則。
3. 單元測試：
   - `meta_of`：假回應的 `videoOwnerRenderer.title` 有 `runs` 時讀出名稱，沒有 `title` 時是 `None`。
   - 觀看頁：卡片的 `channel` 是空的，假的 `next` 回應有名稱，頻道列畫出這個名稱，名稱是連結。
   - 卡片有名稱、回應也有不同的名稱：畫卡片的名稱。

Scope：

- `src/youtube_catalog.rs`
- `src/browse_youtube_watch.rs`

派工順序：#1194 也改 `src/youtube_catalog.rs`。等 #1194 合併後從 main 開工，或依決定 186 從 #1194 的分支開工。

## 5. 驗收條件

1. `cargo test`：第 4 節第 3 點的 3 個測試通過。
2. `cargo test`：開 1 個觀看頁時，`/youtubei/v1/` 請求的路徑與數量和改版前相同（REQ-YT-105）。
3. qa 用 `browse --fake` 開一般卡片的觀看頁：頻道列和改版前相同。
4. qa 在 #1194 合併後用未登入的模式實測：
   1. 開首頁，按 1 張 Shorts 卡片。
   2. 在展開卡按「展開」。觀看頁的頻道列有頻道名稱。
   3. 按頻道名稱。開到這個頻道的頻道頁。
   4. 回應沒有名稱時，在 qa 紀錄寫明。pm 改回「照規格」，sa 把頻道名稱加進 REQ-YT-066 (j) 的 [待觀察] 清單。
