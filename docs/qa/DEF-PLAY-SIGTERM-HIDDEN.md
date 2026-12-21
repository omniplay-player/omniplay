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
