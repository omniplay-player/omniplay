# 測試報告：DEF-BROWSE-SIGTERM

- **Issue／PR：** issue #378，PR #408（head `5963057a`）
- **Review：** PASS（issue #378 lead 留言）
- **合併 commit：** `5b053c8a`（`tools/issue.py merge 408`）
- **版號線：** v0.7.0（`docs/releases/next.md` 的 0.7.0 目標任務。`release/v0.6.0` 已切線，這次合併不進 0.6.0）
- **日期：** 2026-12-21

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md | 13 +++++++++++++
 src/browse.rs | 30 ++++++++++++++++++++++++++++++
```

- 根因：視窗縮小時，eframe 不執行 `App::ui`，只執行 `App::logic`。關閉視窗的 `check_interrupt` 只在 `ui` 中，所以程式停在 `[browse] stopping`。
- 修正：`App::logic` 也呼叫 `check_interrupt`。`check_interrupt` 送出關閉後再要求重畫 1 次。
- `NFVIEW_UI_SCRIPT` 新增 2 個動作：`term=<秒>`（對自己送 SIGTERM）與 `minimize`（縮小視窗）。
- 播放中與正在開始播放的規則沒有修改。

## 檢查程序

1. 合併前確認 PR head 是 `5963057a`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 確認任務在 `docs/releases/next.md` 的 0.7.0 目標任務，而且 `release/v0.6.0` 已切線。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 408`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
7. 用新執行檔執行 `browse --fake tests/fixtures/browse`，從外部送 SIGTERM。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 用暫時的 `HOME` 與 4 個 XDG 變數。
   - SIGTERM 送到 omniplay 程序本身（用 `pgrep` 找 PID），不送到 `headless.sh`。
   - 量從送出 SIGTERM 到程序消失的時間，每 10 ms 檢查 1 次。
8. 用腳本動作 `term=` 重跑 PR 的腳本（驗收 3）。
9. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-BILLBOARD-UNAVAILABLE 合併後）。

只用假資料。platform 沒有送服務的請求。

## 結果

第 7 步：

| 情形 | `NFVIEW_UI_SCRIPT`，送出時間 | log（摘要） | 結束碼 | SIGTERM 到結束 |
|---|---|---|---|---|
| 視窗在前景 | `1.0:key=enter`，第 6 秒 | `stopping`、`interrupted; closing` | 130 | 84 ms |
| 視窗縮小（第 1 次） | `1.0:key=enter;2:minimize`，第 6 秒 | `script minimize`、`stopping`、`interrupted; closing` | 130 | 942 ms |
| 視窗縮小（第 2 次） | 同上 | 同上 | 130 | 569 ms |
| 正在載入排 | `1.0:key=enter`，第 4 秒，`NFVIEW_INJECT_NET_DELAY=0:60:20000:catalog.disney` | `catalog.disney home waits 20000 ms`、`stopping`、`interrupted; closing` | 130 | 79 ms |
| 開著詳細頁 | `2:key=enter;4:key=slash;5:text=接力;7:key=enter;8:key=enter`，第 11 秒 | `page=details open id=89001 kind=show`、`stopping`、`interrupted; closing` | 130 | 144 ms |

第 8 步（腳本自己送 SIGTERM）：

| 腳本 | `script: SIGTERM sent` | `interrupted; closing` | 結束碼 |
|---|---|---|---|
| `1.0:key=enter;3:term=1`（前景） | t=4.000 | t=4.001 | 130 |
| `1.0:key=enter;2:term=3;3:minimize`（縮小） | t=5.000 | t=5.251 | 130 |
| 同上，第 2 次 | t=5.001 | t=5.251 | 130 |
| `1.0:key=enter;2:term=1`，載入延遲（同上） | t=3.000 | t=3.001 | 130 |

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. 根因與修正前秒數 | issue #378、PR #408 | 已寫明。修正前視窗縮小時 45 秒以上不結束 |
| 2. 4 種情形 2 秒內結束，exit 130 | 第 7 步 | 都是 130。最長 942 ms（視窗縮小） |
| 3. 可以重跑的腳本 | 第 8 步 | `term=` 與 `minimize` 動作可用，縮小時 0.251 秒後關閉 |
| 4. build、test、clippy | `tools/issue.py merge 408`（platform-merge） | 都通過。passed 949，failed 0，ignored 4（和修改前相同）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-408.log` |
| 4. PR 的 Actions | `gh pr checks 408` | `linux` pass（3m12s），`windows` pass（1m59s） |
| 4. regress | 第 9 步 | `summary pass=16 diff=0`，`load_max` 是 16.39，`lowload=1` |
| 合併與 push | 同條件 4 | `MERGED PR #408 (DEF-BROWSE-SIGTERM) as 5b053c8a; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `stat` | 前次 31394720 bytes，改後 31354960 bytes |

## 其他

- SIGTERM 送到 `tools/headless.sh` 時，omniplay 會收到 2 次 SIGTERM。`headless.sh` 轉送給 `timeout`，`timeout` 再轉送給整個程序群組。第 2 次是第 2 次按鍵，程式用 `_exit(130)` 立刻結束，log 沒有 `interrupted; closing`。視窗縮小時實測如此：105 ms 結束，結束碼 130。所以第 7 步把 SIGTERM 直接送到 omniplay 程序。issue 的一行試播（`kill -TERM %1`）也送 2 次 SIGTERM。
- PR 的範圍外發現（swe）：播放中縮小視窗再送 SIGTERM，`end_play` 也只在 `ui` 中執行，所以程式不結束。這次合併沒有修改這部分，由 lead 決定（pm 已登錄 DEF-PLAY-SIGTERM-HIDDEN）。
- swe-192 的 worktree 已刪除（分支保留）。
