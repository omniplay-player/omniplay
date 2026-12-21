# qa 報告：DEF-BROWSE-SIGTERM

- **Issue：** #378（PR #408）
- **合併 commit：** `5b053c8a`（0.7.0）。執行檔：用 `git archive` 取出後 build，31354960 bytes，和 platform 的報告相同。
- **日期：** 2026-12-21
- **方式：** issue #378 的驗收 2、3。`browse --fake` 9 次。
- **執行環境：** 每次用新的暫時 `HOME` 與 5 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。假資料取自 `5b053c8a` 的 `tests/fixtures/browse`。只用假資料，沒有送服務的請求。
- **送 SIGTERM 的方法：** 用 `pgrep -f` 找 qa 自己的執行檔路徑開頭的程序，只送給這個 omniplay 程序（不送給 `headless.sh`）。每 10 ms 檢查 1 次程序還在不在。沒有對使用者的 omniplay-dev 送訊號。

## 結果：PASS

### 驗收 2：從外部送 SIGTERM

| 次 | 情形 | `NFVIEW_UI_SCRIPT`，送出時間 | log | 結束碼 | 送出到程序消失 |
|---|---|---|---|---|---|
| fg | 視窗在前景 | `1.0:key=enter`，第 6 秒 | `stopping`，`t=5.803 interrupted; closing` | 130 | 23 ms |
| min | 視窗縮小 | `1.0:key=enter;2:minimize`，第 6 秒 | `t=2.000 script minimize`，`stopping`，`t=6.043 interrupted; closing` | 130 | 524 ms |
| min2 | 視窗縮小（第 2 次） | 同上 | `t=6.057 interrupted; closing` | 130 | 526 ms |
| load | 正在載入排 | `1.0:key=enter`，第 4 秒，`NFVIEW_INJECT_NET_DELAY=0:60:20000:catalog.disney` | `catalog.disney home waits 20000 ms`，`stopping`，`t=3.799 interrupted; closing` | 130 | 35 ms |
| det | 開著詳細頁 | 搜尋「接力」後開詳細頁，第 11 秒 | `page=details open id=89001 kind=show`，`stopping`，`t=10.810 interrupted; closing` | 130 | 24 ms |

- 4 種情形都在 2 秒內結束，結束碼都是 130。最長 526 ms（視窗縮小）。
- 修正前視窗縮小時 45 秒以上不結束（issue #378）。

### 驗收 3：腳本自己送 SIGTERM（`term=`）

| 次 | 腳本 | log | 結束碼 |
|---|---|---|---|
| s-fg | `1.0:key=enter;3:term=1` | `t=3.000 script term=1`，`t=4.000 script: SIGTERM sent`，`t=4.001 interrupted; closing` | 130 |
| s-min | `1.0:key=enter;2:term=3;3:minimize` | `t=3.000 script minimize`，`t=5.251 interrupted; closing` | 130 |
| s-load | `1.0:key=enter;2:term=1`，載入延遲同上 | `t=3.001 interrupted; closing` | 130 |

- 9 次的 `panic` 0 行。
- 驗收 1、4（根因、test、clippy、regress、Actions）引用 platform 的報告。

## 其他

- 觀察（不影響判定）：腳本 `1.0:key=enter;2:minimize;4:key=q` 的 `key=q` 在視窗縮小時沒有執行。程式一直開著，到 `timeout` 第 60 秒送 SIGTERM，`t=60.014 interrupted; closing`，結束碼 124。縮小的視窗收不到按鍵，使用者也不會這樣操作，所以這不是缺陷。縮小時用腳本測按鍵，要先還原視窗。
- 播放中縮小視窗再送 SIGTERM 的情況不在本任務範圍（DEF-PLAY-SIGTERM-HIDDEN）。

## 原始資料

- qa scratchpad 的 `sg/run.sh` 與各次的 log（本機，沒有 commit）。
