# 測試報告：DEF-PLAY-SIGTERM-HIDDEN

- **Issue／PR：** issue #409，PR #410（head `74d8fe17`）
- **Review：** PASS（issue #409 lead 留言）
- **合併 commit：** `952a4658`（`tools/issue.py merge 410`）
- **版號線：** v0.7.0（`docs/releases/next.md` 的 0.7.0 目標任務）
- **日期：** 2026-12-21

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md | 18 ++++++++++++++++++
 src/browse.rs | 21 +++++++++++++++------
```

- 根因：視窗縮小時 eframe 只執行 `App::logic`。`check_interrupt` 在播放中直接返回，要等 `ui` 中的播放器結束。所以 license 不釋放，視窗也不關。
- 修正：中斷後如果在播放中，`check_interrupt` 先執行 `end_play("Ctrl-C")`，釋放 license，再關視窗。
- signal handler 沒有修改。

## 檢查程序

1. 合併前確認 PR head 是 `74d8fe17`，分支的基底是新歷史（`c895a66` 是它的祖先）。UX-DETAIL-FILL 合併後，再用 `git merge-tree` 確認對 main 沒有衝突。
2. 確認任務在 `docs/releases/next.md` 的 0.7.0 目標任務。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 410`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
7. 用新執行檔執行 `browse --fake tests/fixtures/browse`，播放測試內容，從外部送 SIGTERM。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 用暫時的 `HOME` 與 4 個 XDG 變數。
   - SIGTERM 直接送到 omniplay 程序（用 `pgrep` 找 PID）。量從送出到程序消失的時間，每 10 ms 檢查 1 次。
   - A 播放中縮小：`1:key=Enter;2:key=Enter;3:key=Enter;6.5:minimize`（第 3 次是 `9:minimize`）。
   - B 正在開始播放時縮小：`1:key=Enter;2:key=Enter;2.5:start-delay=10;3:key=Enter;3.7:minimize`。
   - C 對照，播放中、視窗在前景：`1:key=Enter;2:key=Enter;3:key=Enter`。
8. 執行 `docs/usage.md` 第 9 節新增的 2 個例子（腳本動作 `term=`）。
9. 用 `tools/regress.sh` 比較新執行檔與前次結果（UX-DETAIL-FILL 合併後）。

只用測試內容與假資料。platform 沒有送 Netflix 或 Disney+ 的請求。

## 結果

第 7 步：

| 情形 | 結束碼 | SIGTERM 到結束 | log（摘要） |
|---|---|---|---|
| A #1 | 130 | 698 ms | `script minimize`、`stopping: the license is released first`、`play end ... via=Ctrl-C license released`、`interrupted; closing` |
| A #2 | 130 | 422 ms | 同上 |
| A #3（播放 6 秒後縮小） | 130 | 570 ms | `first frame`、`clock started` 後才縮小，log 同上 |
| B #1 | 130 | 173 ms | `play cancel ... via=Ctrl-C`、`interrupted; closing`。SIGTERM 比縮小早到，這次不算縮小的情形 |
| B #2 | 130 | 771 ms | `script minimize`、`play cancel ... via=Ctrl-C`、`interrupted; closing` |
| B #3 | 130 | 632 ms | 同 B #2 |
| C #1 | 130 | 588 ms | `play end ... via=Ctrl-C license released`、`interrupted; closing` |
| C #2 | 130 | 705 ms | 同上 |
| C #3（播放 6 秒後） | 130 | 455 ms | 同上 |

- 每次的 `play end` 或 `play cancel` 都在 `interrupted; closing` 之前。
- A #1、C #1、C #2 送出時還在等 license 請求（`waiting for the license request to finish`），`release_ms` 是 138～599。

第 8 步：

| 例子 | `script: SIGTERM sent` | 釋放或取消 | `interrupted; closing` | 結束碼 |
|---|---|---|---|---|
| 播放中縮小 | t=8.001 | t=8.123 `play end ... license released` | t=8.123 | 130 |
| 開始播放時縮小 | t=4.511 | t=4.761 `play cancel` | t=4.804 | 130 |

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. 修正前與修正後的秒數 | PR #410 | swe 修正前：A 3 次都卡住，headless 逾時 KILL（exit 137） |
| 2. 2 秒內結束，exit 130，先釋放再關窗 | 第 7、8 步 | 都是 130，最長 771 ms。順序都正確 |
| 3. 可以重跑的腳本 | 第 8 步 | 2 個例子都通過 |
| 4. build、test、clippy | `tools/issue.py merge 410`（platform-merge） | 都通過。passed 954，failed 0，ignored 4（和修改前相同）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-410.log` |
| 4. PR 的 Actions | `gh pr checks 410` | `linux` pass（3m15s），`windows` pass（2m10s） |
| 4. regress | 第 9 步 | `summary pass=16 diff=0`，`load_max` 是 18.05，`lowload=1` |
| 合併與 push | 同條件 4 | `MERGED PR #410 (DEF-PLAY-SIGTERM-HIDDEN) as 952a4658; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `stat` | 前次 31454152 bytes，改後 31454032 bytes |

## 其他

- 行為差異（PR 已寫明）：視窗在前景時，播放也改由 `logic` 結束。log 少了 `[ui] playback over; closing` 與 `[ui] back via=ended` 2 行。
- SIGTERM 送到 `tools/headless.sh` 時，omniplay 會收到 2 次 SIGTERM（見 `docs/test-reports/DEF-BROWSE-SIGTERM.md`）。所以第 7 步直接送到 omniplay 程序。
- swe-208 的 worktree 已刪除（分支保留）。
