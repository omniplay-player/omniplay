# DEF-YT-SUBS-VTT 驗收（#977，PR #982）

- 版本：main 28b10848（release build，由 git archive 建置）。
- 日期：2026-12-26。
- 方法：
  - `tools/headless.sh` 開 `omniplay browse`，未登入。
  - 每次都用新的暫時 HOME，並設 `XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。
  - 用 `NFVIEW_UI_SCRIPT` 操作。判斷依據是 log 與字幕的版面（`NFVIEW_UI_LAYOUT=1`）。不截圖。
- 結論：驗收 4 PASS。2 部影片都顯示字幕，log 沒有 `load failed`。

## 操作

1. 切到 YouTube 分頁，搜尋影片，開詳細頁，按 Enter 播放。
2. 第 60 s 按 `A` 開啟音軌與字幕面板。面板開啟時，焦點在字幕欄，目前的字幕是「關閉」。
3. 按下方向鍵，再按 Enter，選第 2 個字幕項目。
4. 按 `Esc` 關閉面板，再播約 30 s。

- 用 `TvNYRR_Q-ow` 搜尋時，第 1 個結果是別的影片。所以改用片名的關鍵字搜尋，開到的是 `TvNYRR_Q-ow`。

## 結果

| 影片 | 字幕清單 | 選的字幕 | log | 畫面上的字幕 | `load failed` | 結束碼 |
|---|---|---|---|---|---|---|
| TvNYRR_Q-ow | 關閉、Chinese (Taiwan) | Chinese (Taiwan) | `shown cues=128 latency=30.1ms` | 18 次版面有字幕框 | 0 | 0 |
| 9bZkp7q19f0 | 關閉、Korean (auto-generated)（自動產生） | Korean (auto-generated)（自動產生） | `shown cues=38 latency=32.1ms` | 16 次版面有字幕框 | 0 | 0 |

- 2 部的 log 都是 `subtitles=<語言> via=menu-key`，接著是 `subtitles=<語言> shown cues=<數量>`。
- 9bZkp7q19f0 的字幕框靠左（x=35.6）。TvNYRR_Q-ow 的字幕框在中間。這個差異是否來自字幕本身的位置資訊，這次沒有查。
- 決定 222 播放檢查（同一個 build）：
  - 已登入：結束碼 0，shown=1148，dropped 4（0.35%）。
  - 未登入：結束碼 0，shown=1158，dropped 1（0.09%）。
