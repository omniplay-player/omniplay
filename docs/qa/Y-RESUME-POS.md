# qa：Y-RESUME-POS（#1010，PR #1014）

- 日期：2026-12-26～27
- 版本：main 7a425a03（release build，用 `git archive` 取出這個 commit 再 build）

## 1. 決定 222 播放檢查（驗收第 6 點）

| 模式 | 指令 | 結束碼 | 畫格 | 丟幀 | 影音資料 |
|---|---|---|---|---|---|
| 已登入 | `yt-play aqz-KE-bpKQ 20` | 0 | 1154 | 2（0.17%） | 24481034 bytes |
| 未登入 | `yt-play aqz-KE-bpKQ 20` | 0 | 1153 | 3（0.26%） | 19574637 bytes |

- 2 次都是 58.2 fps，沒有 `request failed`。
- 判定：通過。

## 2. 帳號實測（驗收第 7 點）

- 影片：Spring（WhWc3b3KhnY，公開）。這個帳號沒有播過（YT-RESUME-OBS 只在未登入的瀏覽器播過）。
- 指令：`tools/headless.sh` 開 `browse`（已登入），設 `NFVIEW_UI_LAYOUT=1`。搜尋 WhWc3b3KhnY，在結果按 `Enter`，影片在展開卡播放。
- 帳號在這部影片的觀看位置因此改變。

### 2.1 第 1 次執行：記憶體續播

| 時間點 | log |
|---|---|
| 按 `Enter` | `youtube play request start=0`，`player overlay open service=youtube` |
| 開播 | `playing id=WhWc3b3KhnY ... start_ms=5257`。這次沒有廣告 |
| 播放中 | `stats sent .../api/stats/watchtime` 4 次 |
| 約 69.7 s 後按 `Q` | 1659 格，丟幀 0。`play end ... via=Q`，`player overlay close via=q`，之後再送 1 次 `watchtime` |
| 馬上再按 `Enter` | `youtube resume start=69`，`youtube play request start=69` |
| 開播 | `seek done target=69.000 first_pts=69.000` |
| 8.6 s 後按 `Q` | 207 格，丟幀 0。關閉時再送 1 次 `watchtime` |

- 判定：通過。關掉後馬上再開，從停下的 69 s 接著播，用的是記憶體的位置（驗收寫「約 60 s」，這次播了約 69 s 才關）。
- 結束 omniplay 的時間：23:55 左右。這時服務端最後的位置應該是 77.6 s（第 2 次關閉時的 `player_time_ms 77606`）。

### 2.2 10 分鐘以上後重新開 omniplay

判斷方法照 lead `lead-1010-qa7.md` 與 `lead-1010-qa7b.md`：比較停止位置 S 與開始位置 N。影片長 464.083 s。

| 時間 | 操作 | S | N | log |
|---|---|---|---|---|
| 00:06:55 | 重新開 omniplay，搜尋結果按 `Enter`，8.5 s 後按 `Q` | 77.6 s（23:55，`player_time_ms 77606`） | 0 | `youtube play request start=0` |
| 00:17:03 | 重新開 omniplay，搜尋結果按 `Enter`，1 s 後按 `Q`（還在載入，沒有開播） | 約 7.5 s（00:06，`player_time_ms 7542`） | 0 | `youtube play request start=0` |

- 2 次都從 0 開始，和 S 的差大於「長度的 1% 加 1 s」（5.64 s）。
- 00:18 用 lead 開的測試瀏覽器 9337（已登入）開同 1 個搜尋結果，讀 WhWc3b3KhnY 的 `videoRenderer`，沒有播放：

| 欄位 | 值 |
|---|---|
| `thumbnailOverlayResumePlaybackRenderer.percentDurationWatched` | 沒有這個欄位（overlay 只有 `thumbnailOverlayTimeStatusRenderer`、`thumbnailOverlayToggleButtonRenderer` 2 個、`thumbnailOverlayNowPlayingRenderer`、`thumbnailOverlayLoadingPreviewRenderer`） |
| `isWatched` | 沒有這個欄位 |
| `navigationEndpoint.watchEndpoint.startTimeSeconds` | 沒有這個欄位 |

- 網頁版的搜尋結果也沒有位置，所以 omniplay 從 0 開始是對的。
- 判定（照 `lead-1010-qa7b.md` 第 3 點）：服務未提供，未確認。不算 #1010 的缺陷。
- 卡片的 2 個欄位：omniplay 的 log 沒有，由開始位置與網頁版的欄位推斷（lead 決定）。
- 和 YT-RESUME-OBS 不同：那次 Sprite Fright 播 60 s 約 7 分鐘後，搜尋卡片有 `percentDurationWatched=10`。這次 Spring 在 23:55 停止後 23 分鐘仍沒有。2 次的差別這次沒有查：影片不同，而且 YT-RESUME-OBS 那次在網頁版也開過這部影片（約 1.6 s）。

## 3. 結論

- 決定 222：通過。
- 第 7 點：同一次執行中的記憶體續播通過。服務的位置：服務沒有提供，未確認，不算缺陷。
