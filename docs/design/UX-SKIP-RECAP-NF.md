# UX-SKIP-RECAP-NF：「略過前情提要」按鈕

需求：REQ-UX-037（`docs/requirements/ux-flow.md`）。沿用 UX-SKIP（REQ-UX-030）的按鈕，只加第 2 種範圍。

## 版面

- 位置和「跳過片頭」相同：影片區右下，控制列上緣往上 `MARGIN_BOTTOM`，右緣往左 `MARGIN_RIGHT`。
- 高度 40，樣式相同（底色灰 55、懸停灰 80、外框灰 225、白字 17 pt、圓角 4）。不用服務的品牌樣式（REQ-UX-050）。
- 寬度 228（`theme::player_skip::SIZE_RECAP`）。文字「略過前情提要（Enter）」比片頭按鈕的文字長，180 放不下。右緣對齊不變。

## 狀態

同一時間最多 1 個按鈕。`SkipState` 記目前顯示的種類（片頭或前情提要）。

| 播放位置 | 按鈕 |
|---|---|
| 在片頭範圍 `[開始, 結束)` | 「跳過片頭」（含片頭與前情提要重疊的位置） |
| 只在前情提要範圍 | 「略過前情提要」 |
| 兩者都不在 | 無 |

- 前情提要顯示中，位置進入片頭範圍：前情提要按鈕先消失（log `reason=seek`），下一個畫面週期顯示片頭按鈕。
- 按按鈕或 `Enter`：跳到該範圍的結束位置，按鈕消失（`reason=skip`）。跳完剛好落在另一個範圍內時，那個按鈕接著出現。
- 位置離開範圍：`reason=end`（播過結束）、`seek`（跳出範圍）、`none`（沒有位置）。
- `Enter` 的優先順序和 REQ-UX-030 相同。音軌與字幕選單、選集面板、倒數、連續播放詢問開著時，按鈕不畫，`Enter` 歸它們。

## 資料

- Netflix：manifest `timecodeAnnotations[]` 中第 1 筆 `type == "recap"`（`netflix::recap_range`）。秒數開始進位、結束捨去。沒有這筆、欄位錯誤、結束不大於開始：沒有前情提要。不加請求。
- 路徑：`open_title` → `ui::Config::recap`（`play`）或 `Started::recap`（`browse`）→ `Player::set_skips`。換集、重試時重新取得。
- 假資料：片與集的 JSON 加 `recap_s: [開始, 結束]`，讀法同 `intro_s`（`jrange`）。`tests/fixtures/browse/titles-ux-skip-recap.json`，搜尋「前情測試」：電影有前情提要（5～35 秒）；影集第 1 集前情提要 5～35 秒且片頭 10～40 秒（重疊），第 2 集只有前情提要，第 3 集都沒有。
- Disney+、本機播放、`test-*` 指令：沒有資料，不顯示。

## log

- `[nfmanifest] recap start=<秒> end=<秒>`（沒有時 `recap none`）。
- 播放開始：`[ui] skip recap: <開始>-<結束>s` 或 `[ui] skip recap: (none)`。
- `NFVIEW_UI_LAYOUT=1`：`[ui] t=<t> skip recap show=<位置>`、`[ui] t=<t> skip recap hide=<位置> reason=<end|skip|seek|none>`。跳轉 log 是 `seek via=skip-recap-Enter` 或 `seek via=skip-recap-click`。
