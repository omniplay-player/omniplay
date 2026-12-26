# DEF-YT-WATCH-CLIP 驗收（#974，PR #978）

- 版本：main 79c1a52b（release build，由 git archive 建置）。比較的版本是 28b10848（#978 合併前）。
- 日期：2026-12-26。
- 方法：
  - `tools/headless.sh` 開 `omniplay browse`，未登入。
  - 用暫時的 HOME，並設 `XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。
  - 搜尋片名的關鍵字，開 TvNYRR_Q-ow 的觀看頁。用下方向鍵捲動 8 次。
  - 判斷依據是 log（`NFVIEW_UI_LAYOUT=1`）。不截圖。
- 結論：章節的部分 PASS。真實回應讀到 7 個章節，修改前是 14 個。

## 結果

| 版本 | 觀看頁的回應 | 版面 |
|---|---|---|
| 28b10848（修改前） | `watch reply chapters=14` | 沒有記錄 |
| 79c1a52b（修改後） | `watch reply chapters=7 related=20 comments=true` | `chapters=7`，捲動 8 次都是 7 |

- 作者說真實回應讀到 7 個章節。這次用 main 的執行檔確認是 7 個。
- 修改前的 14 個是同一組 7 個章節讀了 2 次。所以畫面上出現 2 組。
- 反白列：
  - 版面的 log 沒有記錄哪一列反白，所以不能直接確認。
  - 依程式，反白的是開始時間在目前位置的章節。現在 0 s 開始的章節只有 1 個，所以只有 1 列可以反白。
  - 原本多出來的反白列，是第 2 組的第 1 列（也是 0 s 開始）。現在沒有第 2 組。
- 結束碼是 0。

## 沒有驗收的部分

- 左邊看不到的字（「返回」、標題、頻道名的第 1 個字）：`docs/design/DEF-YT-WATCH-CLIP.md` 第 2 節判定不是缺陷，這張單不改內距。所以這次沒有驗收。
