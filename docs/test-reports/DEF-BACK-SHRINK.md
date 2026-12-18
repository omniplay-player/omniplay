# 測試報告：DEF-BACK-SHRINK

- **Issue／PR：** issue #358，PR #361（head `0e3382f6`）
- **Review：** PASS（issue #358 lead 留言）
- **合併 commit：** `341077fb`（`tools/issue.py merge 361`）
- **版號線：** v0.6.0 的目標任務，也是 v0.5.0 的修正。合併後 pick 到 `release/v0.5.0`（`d5867fa3`），出 rc.3（`handoff/RC-v0.5.0-pm.md` 第 12 節）
- **日期：** 2026-12-18

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md |  1 +
 src/ui.rs     | 61 ++++++++++++++++++++++++++++++++++++++++++++++++++++++-----
```

視窗最大化時，在影片畫面按住拖動不移動視窗（REQ-PLAY-044 (g)）。超過門檻時印 1 行 `[ui] t=<t> window drag skipped (maximized)`，不算點一下，也不算雙擊的其中 1 下。test-play 的 `NFVIEW_UI_SCRIPT` 新增 `maximize=on|off`。

## 檢查程序

1. 合併前確認 PR head 是 `0e3382f6`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。PR 的 Actions（`linux`、`windows`）都通過。
2. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
3. 合併經 `tools/lowload.sh --max 20 --hold 30` 等負載降下來，再執行 `tools/issue.py merge 361`。
4. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
5. 用新執行檔執行 triage 驗收 2 的 `test-play 30`。指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`，用暫時的 `HOME` 與 3 個 XDG 變數，視窗 1280x720。Wayland 與 X11（`NF_HEADLESS_X11=1`）各執行 2 次：
   - 最大化：`2:maximize=on;4:drag=400,200,100,0;8:tap=400,200;10:key=space;14:key=q`
   - 不最大化：同上，拿掉 `2:maximize=on`
6. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-NF-PINOT-NOCACHE 合併後）。

只用 Sintel。platform 沒有送服務的請求。

## 結果

| 執行 | `window drag start` | `window drag skipped` | 之後 |
|---|---|---|---|
| Wayland，最大化 | 0 行 | t=4.047 1 行 | t=8.229 `pause via=click`，t=10.000 `play via=space`，t=14.001 `quit via=Q` |
| X11，最大化 | 0 行 | t=4.008 1 行 | t=8.203 `pause via=click`，t=10.001 `play via=space`，t=14.002 `quit via=Q` |
| Wayland，不最大化 | t=4.047 1 行 | 0 行 | t=8.230 `pause via=click`，t=10.001 `play via=space` |
| X11，不最大化 | t=4.007 1 行 | 0 行 | t=8.185 `pause via=click`，t=10.000 `play via=space` |

| 驗收條件 | 結果 |
|---|---|
| 1. 單元測試 | `windrag_g_no_drag_when_maximized` 與其他 9 個 `windrag_*` 都是 ok |
| 2. headless | 見上表。4 次的結束碼都是 0，`panic` 0 行 |
| 3. 使用者桌面 | 不在本任務。qa 在 rc.3 轉使用者確認 |
| build、test、clippy | 都通過。lib 863 passed，4 ignored，0 failed（前次 862）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-361.log` |
| regress | `summary pass=16 diff=0`。`load_max` 是 22.84 |
| PR 的 Actions | `linux` pass（3m24s），`windows` pass（1m39s） |
| 合併與 push | `MERGED PR #361 (DEF-BACK-SHRINK) as 341077fb; pushed main`。作者都是 `wusung` |
| 執行檔大小 | 前次 31267280 bytes，改後 31269224 bytes |

## release 線

修正 commit 對 `release/v0.5.0`（`a5726faa`）模擬 cherry-pick 沒有衝突。platform 用 `tools/release.py pick 0.5.0 341077fb` pick 到 release 線，結果是 `d5867fa3`（`src/ui.rs`、`docs/usage.md`）。之後出 rc.3，結果見 `docs/releases/v0.5.0-rc.3.md`。

## 其他

- swe-182 的 worktree 已刪除（分支保留）。它的 scratchpad 有 `target/` 與 `target-diag/`（合計約 2.8 GB），platform 已刪除。
