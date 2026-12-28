# DEF-YT-SHORTS-ROW：首頁的 2 個 Shorts 區塊都放在第 1 列影片上面

- 回報：qa（`docs/qa/Y-SHORTS-SHELF.md` 第 2.2 節），#1193，2026-12-29。
- 現象：已登入的真的首頁有 2 個 Shorts 區塊，log 都是 `[youtube] shorts shelf row=0 cards=9`，3 次開啟都相同。2 個區塊連在一起，放在第 1 列影片的上面。網頁版的 `rowIndex` 是 1 與 3，或 2 與 4。
- 結論（推論，待第 4 節的觀察確認）：服務送出的回應很可能沒有 `rowIndex`。網頁版的 `rowIndex` 由網頁的程式依版面算出，再寫進記憶體裡的 `ytInitialData`。觀察紀錄讀的是頁面執行後的 `ytInitialData`，所以看得到。omniplay 收到的是原始的回應，沒有這個鍵，程式就用 0。
- 處理：REQ-YT-201 (b) 照 `rowIndex` 放區塊。這個前提不成立時，要由 sa 改規格，改成照區塊在 `contents[]` 裡的位置放。不屬於決定 259 的 8 項，不用 lead。
- 依據的版本：main 42eabe11。

## 1. 程式

- `src/youtube_catalog.rs` 第 1331 行：`rowIndex` 是數字或數字字串時讀它，沒有時用 0。log 的 `row=` 印這個值，所以分不出「沒有鍵」與「值是 0」。
- `ShortsShelf`（第 343～350 行）只記 `row`、`title`、`cards`。區塊在 `contents[]` 的位置沒有記下來。
- `src/browse_youtube.rs` 第 944 行：區塊的列是 `row` 與 `after.div_ceil(cols)` 的較大值。`after` 是載入這一頁以前已經顯示的影片數（第 909～911 行），第 1 頁是 0（第 1621 行）。所以第 1 頁的 2 個區塊都在第 0 列，也就是第 1 列影片的上面。
- 程式照 REQ-YT-201 (b) 寫，沒有寫錯。問題在 `rowIndex` 這個資料的來源。

## 2. 為什麼推論回應沒有 `rowIndex`

1. 讀法：`docs/qa/Y-SHORTS-OBS.md` 的方法是 `Runtime.evaluate` 讀 `ytInitialData` 與 DOM。讀之前，頁面先往下捲到 6000 px 再捲回來。這時讀到的物件已經由網頁的程式改過，不是服務送出的原始內容。
2. `rowIndex` 跟著視窗改變：同一次開啟，1920x1080 與 1280x720 的值不同（觀察紀錄第 1、5.1 節）。服務送出首頁時，不知道之後的視窗大小。
3. `rowIndex` 和資料對不上，和 DOM 對得上（觀察紀錄第 5.2 節）：
   - 1920x1080 的第 1 個區塊前面，資料只有 4 項，`rowIndex` 卻是 2。
   - 照 DOM 的 6 個項目、每列 3 張算，才是 2。
   - 服務算的值會和資料對得上。
4. omniplay 的 log：2 個區塊都是 `row=0`，3 次都相同。服務算的值不會 2 個區塊都是 0（REQ-YT-201 (a) 的觀察：區塊前後都有影片）。

這 4 點都和「網頁的程式算出 `rowIndex`」相符。但我沒有看過原始的回應，所以這是推論。

## 3. 修正方向（要 sa 改規格）

REQ-YT-201 (b) 改成照區塊在 `contents[]` 的位置放：

- 區塊之前的一般影片數是 N：在 `contents[]` 裡排在這個區塊前面、而且畫成卡片的影片。廣告與丟掉的項目不算。
- 2 欄（REQ-YT-180）時，區塊放在第 `ceil(N / 2)` 列影片的下面。這和現在第 944 行處理 `after` 的方法相同。
- 一般影片的順序照 `contents[]` 不變（REQ-YT-201 (b) 原本的規定）。N 是奇數時，區塊上面那列的第 2 張是區塊後面的影片。
- 回應有 `rowIndex` 時要不要用，由 sa 決定。我建議不用：它是照網頁版每列 3 張算的，和 omniplay 的 2 欄不同。

程式的修改（sa 定案後，pm 開任務）：

- `src/youtube_catalog.rs`：`ShortsShelf` 記下區塊前面的影片數。log 改成 `row=<列> before=<影片數>`，同時印出有沒有 `rowIndex`（例如 `row_index=none`）。
- `src/browse_youtube.rs`：第 944 行改用新的值。
- Scope 就是這 2 個檔。不是高風險。

## 4. 確認推論的觀察（交 qa，低優先）

用 `tools/cred_browser.py open youtube` 開 9337，照 `docs/qa/Y-SHORTS-OBS.md` 的方法，另外看原始的內容：

1. 開 `Network`，取首頁文件（`/`）的回應本文。在程式內找 `ytInitialData` 的 JSON 字串。
2. 這段字串裡有沒有 `"rowIndex"`。只記有或沒有，與 `richShelfRenderer` 的鍵名。
3. 和頁面執行後的 `ytInitialData`（現在的讀法）比較。後者有、前者沒有，第 2 節的推論成立。

omniplay 用 `/youtubei/v1/browse` 的 `FEwhat_to_watch` 取首頁，不是讀首頁文件。網頁版第 1 頁的資料在首頁文件裡。所以第 4 節只能確認網頁的程式會不會加 `rowIndex`。omniplay 收到的回應有沒有這個鍵，看修正後的 `row_index=` log。

## 5. 驗收條件（修正後）

1. `cargo test`：假的首頁回應有 2 個區塊，沒有 `rowIndex`。第 1 個區塊前面有 4 部影片，第 2 個區塊前面有 10 部影片，中間有 1 個 `adSlotRenderer`。第 1 個區塊在第 2 列影片的下面，第 2 個區塊在第 5 列影片的下面。
2. `cargo test`：區塊前面有 3 部影片，區塊在第 2 列影片的下面。一般影片的順序和假回應相同。
3. qa 用真的首頁開 3 次：log 的 2 個區塊 `row=` 不是 0，2 個區塊的 `row=` 不同。區塊的前後都有影片的列（REQ-YT-201 (a)）。
4. log 有 `row_index=` 的值。qa 記下有沒有 `rowIndex`，結果寫進 `docs/qa/Y-SHORTS-SHELF.md`。
