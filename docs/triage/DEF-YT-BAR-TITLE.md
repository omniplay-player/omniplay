# DEF-YT-BAR-TITLE：YouTube 播放的控制列顯示「YouTube」，不是影片標題

- 回報：pm（19.png 第 3 項，REQ-UX-020，sa ae393f83），2026-12-29。
- 現象：控制列中間的文字是「YouTube」。REQ-UX-020 要求控制列顯示片名。
- 結論：缺陷，根因確認。候選根因大致正確。更具體地說，播放啟動時，影片標題沒有傳到控制列，控制列用的是 `youtube_open` 的預設常數。
- 高風險：不屬於決定 259 的 8 項。pm 可以直接開任務。
- 不與 #1206（DEF-YT-EXPAND-CHANNEL）合併：控制列與展開卡的資訊列是不同的位置、不同的程式。
- 依據的版本：main 3d99d754。

## 1. 根因

控制列的文字由 `cfg.bar_title` 決定（`src/ui.rs` 第 628 行 `bar_text: cfg.bar_title.text()`）。YouTube 播放時，這個值來自兩處：

1. `src/youtube_open.rs` 第 263 行：`config()` 設 `bar_title: ui::BarTitle::movie(BAR_TITLE)`，`BAR_TITLE` 是常數「YouTube」（第 31 行）。
2. `src/browse.rs` 第 5999～6003 行：
   ```
   // YouTube has no details page: its opener names the video (`youtube_open`).
   if key.service != ServiceId::YouTube {
       opened.cfg.bar_title = bar;
   }
   ```
   YouTube 不設 `bar_title`，保留 opener 的「YouTube」。註解說 opener 會設影片名稱，但 `youtube_open` 沒有做，它只有常數。

另外，`bar` 本身也是空的。`start_work` 收到的 `bar` 來自 `self.model.bar_title(req)`（`src/browse.rs` 第 4836 行）。這個函式在 `details` 是 None 時回傳 `BarTitle::default()`。YouTube 沒有詳細頁，所以 `details` 是 None，`bar` 永遠是空的。

所以 YouTube 的控制列沒有任何路徑會帶入標題。

## 2. 影片標題在哪裡

- 播放由 `yt_take_play`（`src/browse.rs` 第 9940 行附近）啟動。它呼叫 `nav.yt.take_play()`，只拿到 `(id, start)`。
- 影片標題在卡片裡：`YtCard.title`。`take_play` 之後 `playing_card()`（`src/browse_youtube.rs` 第 1946 行）會回傳這張卡片，因為 `take_play` 設了 `self.playing = Some(id)`。
- 展開卡的資訊列也用 `playing_card().title`（`src/browse.rs` 第 7590 行附近的 `overlay_info`）。所以控制列用同一個來源，不需要新的請求（REQ-YT-105）。

## 3. 修正建議

### 3.1 `src/browse.rs`

1. `App::yt_take_play`：在 `take_play()` 之後、`overlay_close` 之前，記下這部影片的標題。例如 `self.flow.yt_title = Some((key.clone(), title))`，做法與 `yt_start` 相同。
2. 新增欄位 `yt_title: Option<(TitleKey, String)>`，預設 None。
3. `App::start_work`（第 7907 行附近）：YouTube 時，`bar` 用 `ui::BarTitle::movie(title)`。沒有標題時（例如 `yt-play` 指令沒有卡片），用 `ui::BarTitle::movie(youtube_open::BAR_TITLE)`，保留現在的行為。
4. 第 5999～6003 行：移除 YouTube 的例外，改成一律 `opened.cfg.bar_title = bar`。`bar` 現在一定有值。註解改成「YouTube 的 `bar` 由 `start_work` 從卡片標題給」。
5. 第 12001 行 `t.label = self.model.bar_title(&req).text()`：YouTube 的過場畫面也會顯示空字串。這裡改成和 `start_work` 相同的來源。

### 3.2 `src/youtube_open.rs`

- `BAR_TITLE` 保留，作為沒有標題時的後備值。
- `config()` 的 `bar_title` 不變，`yt-play` 指令照舊。

### 3.3 Scope

- `src/browse.rs`
- `src/youtube_open.rs`（只改註解，說明 `BAR_TITLE` 是後備值）

`src/browse_youtube.rs` 不需要改，`playing_card()` 已經提供標題。

## 4. 驗收條件

1. `cargo test`（`src/browse.rs`）：假的 YouTube 卡片標題是「標題甲」，播放後控制列的文字是「標題甲」，不是「YouTube」。
2. `cargo test`：沒有卡片的 YouTube 播放（`yt-play` 或後備）：控制列是「YouTube」。
3. `cargo test`：Netflix 的控制列文字不變（`browse.rs` 第 15171 行附近的測試仍通過）。
4. `cargo test`：過場畫面（第 12001 行）的 `label` 和控制列相同。
5. qa 用 `browse --fake` 從首頁與觀看頁各播 1 部，截圖看控制列中間是影片標題。用 `tools/headless.sh`。
6. `youtube_open.rs` 的 `bar_title_is_youtube` 測試保留（`config(None)` 仍是「YouTube」）。

## 5. 注意

- 標題可能很長。控制列的片名由 `player_bar.rs` 截斷，和 Netflix 相同，不需要另外處理。
- 展開卡的資訊列（#1206）與控制列的修正互不影響。兩者都讀 `playing_card().title`，但不共用程式。
