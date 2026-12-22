# qa 報告：DEF-PLAY-SIGTERM-HIDDEN

- **Issue：** #409（PR #410）
- **合併 commit：** `952a4658`（0.7.0）。執行檔：用 `git archive` 取出後 build，31454032 bytes，和 platform 的報告相同。
- **日期：** 2026-12-21
- **方式：** issue #409 的驗收 2、3。`browse --fake` 8 次，播公開測試內容 Sintel。
- **執行環境：** 每次用新的暫時 `HOME` 與 5 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`，加 `--fake-delay-ms 0`。假資料取自 `952a4658`。沒有送服務的請求。
- **送 SIGTERM 的方法：** 用 `pgrep -f` 找 qa 自己的執行檔路徑開頭的程序，只送給這個 omniplay 程序。每 10 ms 檢查 1 次程序還在不在。沒有對使用者的 omniplay-dev 送訊號。

## 結果：PASS

### 驗收 2：從外部送 SIGTERM

| 次 | 情形 | 腳本，送出時間 | log（摘要） | 結束碼 | 送出到程序消失 |
|---|---|---|---|---|---|
| a1 | 播放中縮小 | `1:key=Enter;2:key=Enter;3:key=Enter;6.5:minimize`，第 9 秒 | `first frame`，`t=6.515 script minimize`，`stopping: the license is released first`，`t=9.054 play end ... via=Ctrl-C license released`，`t=9.054 interrupted; closing` | 130 | 529 ms |
| a2 | 同上 | 同上 | `t=9.062 play end ... license released`，`t=9.062 interrupted; closing` | 130 | 535 ms |
| a3 | 播放 6 秒後縮小 | `...;9:minimize`，第 12 秒 | `t=12.060 play end ... license released`，`interrupted; closing` | 130 | 536 ms |
| b1 | 正在開始播放時縮小 | `1:key=Enter;2:key=Enter;2.5:start-delay=10;3:key=Enter;3.7:minimize`，第 4.5 秒 | `t=3.713 script minimize`，`stopping: the playback start is cancelled`，`t=4.546 play cancel ... via=Ctrl-C`，`t=4.553 interrupted; closing` | 130 | 536 ms |
| b2 | 同上 | 同上 | `t=4.546 play cancel`，`t=4.553 interrupted; closing` | 130 | 536 ms |
| c1 | 對照：播放中，視窗在前景 | `1:key=Enter;2:key=Enter;3:key=Enter`，第 9 秒 | `t=8.806 play end ... via=Ctrl-C license released`，`interrupted; closing` | 130 | 59 ms |

- 都在 2 秒內結束，結束碼都是 130。最長 536 ms。
- 每次的 `play end` 或 `play cancel` 都在 `interrupted; closing` 之前或同一格。
- a1～a3、c1：`license request` 1 次，`license released` 1 次。b1、b2：license 請求前就取消，0 次。
- c1 的 log 沒有 `playback over` 與 `back via=ended`（PR 已寫明的行為差異）。

### 驗收 3：`docs/usage.md` 的 2 個例子（`term=`）

| 次 | 腳本 | log | 結束碼 |
|---|---|---|---|
| u1 | `1:key=Enter;2:key=Enter;3:key=Enter;6:term=2;6.5:minimize` | `t=6.506 script minimize`，`t=8.263 play end ... license released`，`t=8.263 interrupted; closing` | 130 |
| u2 | `1:key=Enter;2:key=Enter;2.5:start-delay=10;3:key=Enter;3.5:term=1;3.7:minimize` | `t=3.706 script minimize`，`t=4.756 play cancel ... via=Ctrl-C`，`t=4.804 interrupted; closing` | 130 |

- 8 次的 `panic` 0 行。
- 驗收 1、4（修正前的秒數、test、clippy、regress、Actions）引用 platform 的報告。

## 原始資料

- qa scratchpad 的 `ph2/run.sh` 與各次的 log（本機，沒有 commit）。

## v0.7.0-rc.1 重測

- **版本：** v0.7.0-rc.1（`db917099`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `31af36fd17610953`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-22 19:05～19:06
- **執行環境：** 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。主 tree 的 `tools/headless.sh`，視窗 1280x720。設 `OMNIPLAY_NO_AUDIO=1`、`NFVIEW_UI_LAYOUT=1`。`browse --fake` 加 `--fake-delay-ms 0`。假資料取自 `db917099` 的 `tests/fixtures/browse`。播公開測試內容 Sintel。沒有送服務的請求。
- **執行檔的副本：** 使用者的 omniplay-dev 與其他助手的 omniplay-rc 同時在執行。所以 qa 把 rc 的執行檔複製到自己的工作目錄，執行這個副本。副本的 sha256 和 `~/.local/bin/omniplay-rc` 相同（`31af36fd17610953`…），31931744 bytes。
- **送 SIGTERM 的方法：** 用 `pgrep -f` 找副本的完整路徑開頭的程序，每次只找到 1 個。只送給這個 omniplay 程序，不送給 `headless.sh`。每 10 ms 檢查 1 次程序還在不在。沒有對其他程序送訊號。
- **腳本：** 和 main 的 a1、b1、u1 相同。a1：`1:key=Enter;2:key=Enter;3:key=Enter;6.5:minimize`，第 9 秒送出。b1：`1:key=Enter;2:key=Enter;2.5:start-delay=10;3:key=Enter;3.7:minimize`，第 4.5 秒送出。u1：`1:key=Enter;2:key=Enter;3:key=Enter;6:term=2;6.5:minimize`。3 次各執行 1 次。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 驗收 2：播放中縮小，外部 SIGTERM（a1） | PASS | `first frame`，`t=6.501 script minimize`，`stopping: the license is released first`，`t=8.445 play end id=95034003 via=Ctrl-C license released`，`t=8.445 interrupted; closing`。結束碼 130。送出到程序消失 540 ms。`license request` 1 行，`license released` 1 行 |
| 驗收 2：正在開始播放時縮小，外部 SIGTERM（b1） | PASS | `t=3.712 script minimize`，`stopping: the playback start is cancelled, its license is released first`，`t=4.655 play cancel id=95034003 via=Ctrl-C`，`t=4.704 interrupted; closing`。結束碼 130。送出到程序消失 578 ms。`license request` 0 行 |
| 驗收 3：`docs/usage.md` 的例子（u1） | PASS | `t=6.514 script minimize`，`t=8.001 script: SIGTERM sent`，`t=8.091 play end id=95034003 via=Ctrl-C license released`，`t=8.091 interrupted; closing`。結束碼 130 |
| 單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.7.0-rc.1.log`）：lib `1024 passed; 0 failed; 4 ignored`，另一組 `24 passed`。main 的報告沒有列出本任務的測試名稱 |
| log | PASS | 3 次的 `panic` 0 行，`unknown action` 0 行 |

- 3 次都在 2 秒內結束。`play end` 或 `play cancel` 都在 `interrupted; closing` 之前或同一格。結果和 main 相同。
- main 的 a1 送出到程序消失是 529 ms，rc 是 540 ms。b1 是 536 ms 與 578 ms。
- main 的 a2、a3、b2、c1、u2 這次沒有重跑。
- 其他驗收引用 main 的結果（本報告上方）。
