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

## v0.7.0-rc.1 重測

- **版本：** v0.7.0-rc.1（`db917099`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `31af36fd17610953`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-22 19:04～19:05
- **執行環境：** 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。主 tree 的 `tools/headless.sh`，視窗 1280x720。設 `OMNIPLAY_NO_AUDIO=1`、`NFVIEW_UI_LAYOUT=1`。`browse --fake` 加 `--fake-delay-ms 0`。假資料取自 `db917099` 的 `tests/fixtures/browse`。只用假資料，沒有送服務的請求。
- **執行檔的副本：** 使用者的 omniplay-dev 與其他助手的 omniplay-rc 同時在執行。所以 qa 把 rc 的執行檔複製到自己的工作目錄，執行這個副本。副本的 sha256 和 `~/.local/bin/omniplay-rc` 相同（`31af36fd17610953`…），31931744 bytes。
- **送 SIGTERM 的方法：** 用 `pgrep -f` 找副本的完整路徑開頭的程序，每次只找到 1 個。只送給這個 omniplay 程序，不送給 `headless.sh`。每 10 ms 檢查 1 次程序還在不在。沒有對其他程序送訊號。
- **腳本：** fg：`1.0:key=enter`，第 6 秒送出。min：`1.0:key=enter;2:minimize`，第 6 秒送出。s-min：`1.0:key=enter;2:term=3;3:minimize`。3 次各執行 1 次。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 驗收 2：外部 SIGTERM，視窗在前景（fg） | PASS | `[browse] stopping`，`t=5.788 interrupted; closing`。結束碼 130。送出到程序消失 36 ms |
| 驗收 2：外部 SIGTERM，視窗縮小（min） | PASS | `t=2.000 script minimize`，`[browse] stopping`，`t=5.908 interrupted; closing`。結束碼 130。送出到程序消失 585 ms |
| 驗收 3：腳本送 SIGTERM，視窗縮小（s-min） | PASS | `t=2.000 script term=3`，`t=3.001 script minimize`，`t=5.003 script: SIGTERM sent`，`t=5.254 interrupted; closing`。結束碼 130 |
| 單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.7.0-rc.1.log`）：lib `1024 passed; 0 failed; 4 ignored`，另一組 `24 passed`。main 的報告沒有列出本任務的測試名稱 |
| log | PASS | 3 次的 `panic` 0 行，`unknown action` 0 行 |

- 3 次都在 2 秒內結束。結果和 main 相同。main 的 min 是 524 ms 與 526 ms，rc 是 585 ms。
- main 的「正在載入排」（load）與「開著詳細頁」（det）這次沒有重跑。
- 其他驗收引用 main 的結果（本報告上方）。
