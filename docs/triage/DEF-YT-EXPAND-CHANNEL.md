# DEF-YT-EXPAND-CHANNEL：展開卡的資訊列沒有頻道名稱

- 回報：pm（使用者截圖 19.png，v0.28.0，直式短片的展開卡），2026-12-29。
- 依據：REQ-YT-150 (c) 的資訊列有頻道。(4) 驗收要求頻道名稱和假資料相同（sa，d8c9143b）。
- 結論：缺陷。展開卡的資訊列直接畫卡片的 `channel`，沒有用 #1195（DEF-YT-WATCH-CHANNEL）加上的回應名稱。直式短片的卡片沒有頻道名稱，所以列是空的。
- 高風險：不屬於決定 259 的 8 項。pm 可以直接開任務。
- 依據的版本：main b2416ce4。

## 1. 根因

`src/browse.rs` `overlay_info`（約 7563 行）：

- 第 7589 行：`line(1.0, left, &card.channel, th::CARD_TEXT)`。畫頻道名稱。
- 第 7594 行：懸停時再畫一次 `&card.channel`。
- 資料來源是 `playing_card()`，也就是卡片本身的 `channel`。Shorts 卡片的 `channel` 是空字串（REQ-YT-200 (b)，只有 5 個欄位）。

#1195 的修正已經在 main（c3bc75be）：

- `src/browse_youtube_watch.rs` 第 717～719 行 `channel_name()`：卡片的名稱是空的時，用 `meta.channel`（回應的名稱）。
- 觀看頁的頻道列（第 1268 行）與頻道連結（第 724 行）都改用 `channel_name()`。

展開卡沒有改。所以 `overlay_info` 還是只讀卡片。

連帶的問題：第 7589 行的 `name` 是空字串的版面，名稱的點選區也是空的。`playing_channel()` 用的是 `channel()`，它已經用 `channel_name()`，所以點選的判斷是有名稱的，但畫面上沒有字可以點。

## 2. 資料確認

- 展開卡的播放由 `Watch::open` 建立（`src/browse_youtube_watch.rs` 第 279～281 行）。開啟時就要求頁面資料（`request_info` → `watch_full`，第 367～373 行），所以 `meta.channel` 會由 `next` 回應填入。
- `WatchMeta.channel` 讀 `videoOwnerRenderer.title`（`src/youtube_catalog.rs` 第 1541 行）。
- 所以修正所需的資料已經在展開卡的 Watch 裡，不需要多送請求（REQ-YT-105）。

## 3. 修正建議

- `src/browse.rs` `overlay_info`：把第 7589、7594 行的 `card.channel` 換成回應有名稱時的值。最簡單的做法是讓 `browse_youtube_watch.rs` 的 `channel_name()` 變成 `pub`，然後在 `Watch` 加一個 `pub fn channel_text(&self) -> &str`，`overlay_info` 呼叫它。
- 規則與觀看頁相同。卡片有名稱用卡片的，沒有時用回應的（REQ-YT-150 (4)）。
- Scope：
  - `src/browse.rs`
  - `src/browse_youtube_watch.rs`

## 4. 驗收條件

1. `cargo test`：假的展開卡資料沒有頻道名稱，假的 `next` 回應有名稱。資訊列畫出這個名稱。名稱可以點選，點選後開頻道頁（REQ-YT-170 (a)）。
2. `cargo test`：卡片有名稱、回應名稱不同：畫卡片的名稱。
3. `cargo test`：兩者都沒有名稱：資訊列的頻道行是空的，沒有點選區。
4. qa 用未登入模式：首頁按 1 張 Shorts 卡片，展開卡的資訊列要有頻道名稱。回應沒有名稱時，在 `docs/qa/` 記錄，並通知 sa 把它加進 REQ-YT-150 (4) 的 [待觀察]。
5. 修正後，#1195 的觀看頁測試仍通過。

## 5. 與 #1195 的關係

- 同一個原因（卡片沒有名稱），修正的位置不同：#1195 修觀看頁，本單修展開卡。
- 展開卡的修正依賴 #1195 已經加的 `meta.channel`。不需要再改 `youtube_catalog.rs`。
