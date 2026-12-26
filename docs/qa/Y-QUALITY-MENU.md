# Y-QUALITY-MENU 驗收 4（qa，issue #782）

- 日期：2026-12-26 00:10（台北）。
- 執行檔：main 54045310 的 release build（含 swe a4cb21c4、design 84426f65、revert #882）。從 commit 用 `git archive` 建置。
- 判定：**PASS**

## 方式

- `yt-play` 沒有畫質選單：選單只接在 browse 的播放上（`youtube_open::quality_hook`）。`yt-play` 按 `H` 沒有反應，所以改用 browse。
- 主 tree 的 `tools/headless.sh` 開 `browse`，用真實的 YouTube cookie。
- 步驟：
  1. 搜尋片名，開第 1 個結果（`f7NwyBnIRTE`），按 `Enter` 播放。
  2. 播放後約 4 s 按 `H`，按 2 次 `↓`，按 `Enter`，選 720p。
  3. 約 26 s 再按 `H`，按 2 次 `↑`，按 `Enter`，選回「自動」。
  4. 約 46 s 後按 `q` 結束。

## 結果

| 項目 | 結果 | 依據 |
|---|---|---|
| 選單項目 | 符合 | `quality menu open: 自動 1080p 720p 480p 360p 240p 144p (current 自動)`，由高到低 |
| 選 720p | 符合 | `quality menu pick 720p via=menu-key`、`quality pick itag=298` |
| 720p 之後的請求 | 符合 | 下 1 個請求 `request #7`：`player_time_ms 5779`，`selected video itag 298`。之後收到 8 個 itag 298 的 media header |
| 選回「自動」 | 符合 | 第 2 次開選單是 `(current 720p)`，`quality menu pick 自動 via=menu-key`、`quality pick itag=auto` |
| 自動之後的請求 | 符合 | 下 1 個請求 `request #23`：`player_time_ms 27784`，`selected video itag 299` |
| log 的 height | 符合 | 開始 `selected video itag=299 height=1080`。選 720p 後是 298（720p），選回自動後是 299 |
| 畫面 | 照常 | `frames: shown=3002 dropped=136 (4.33%) span=55.31s avg_fps=54.26` |
| 聲音 | 照常 | 音訊軌一直是 itag 258，沒有音訊的錯誤行。聲音送到無頭顯示的靜音裝置，沒有用耳朵聽 |

- 畫面截圖：omniplay 只允許截測試內容，YouTube 的畫面不能截（`shot refused: not test content`）。畫面以 `frames:` 那行為準。
- 丟幀率 4.33%，比同一部機器 20 s 播放的 0.00%～0.35% 高。換畫質有重載影片軌，可能是原因。這次只記錄。

## 另外記錄：腳本最後的 `q`

- 這次的結束碼是 124：`tools/headless.sh` 到 220 s 的上限才停止 browse。
- 原因在 qa 的腳本，不是程式的缺陷（triage 的 DEF-BROWSE-QUIT-HANG）：
  - 播放中的 `Q` 是離開播放，不是結束 browse（REQ-BRW-024）。腳本之後沒有再送按鍵。
  - `[browse] stopping` 是逾時時 `headless.sh` 送 TERM 印的。
- 之後的腳本：播放中送 2 次 `q`，搜尋頁先 `Esc` 再 `q`。用 log 的 `quit via=Q` 判斷有沒有結束。

## 測試對設定的影響

- 第 1 次用 `yt-play` 試的時候，選單沒有開，`↓` 改成調音量，存檔的音量從 28 變成 8。
- browse 那次開始時讀到的音量是 28。腳本為了恢復按了 2 次 `↑`，存檔變成 48。
- 之後用 `yt-play` 按 2 次 `↓`，存檔的音量改回 28（`volume saved=28`），和測試前相同。
