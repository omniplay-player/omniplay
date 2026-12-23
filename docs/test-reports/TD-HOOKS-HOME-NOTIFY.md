# 測試報告：TD-HOOKS-HOME-NOTIFY

- **Issue／PR：** issue #494，PR #495（head `58b3011f`）
- **Review：** PASS（head `58b3011f`）
- **合併 commit：** `a6fe508f`（`tools/issue.py merge 495`）
- **版號線：** v0.13.0（pm 在 `3737f0b7` 列入目標任務）
- **日期：** 2026-12-23

## 改動檔案（合併 commit 相對 main）

```
 tools/hooks/ask_guard.py     |  4 +--
 tools/hooks/common.py        | 24 ++++++++++++--
 tools/hooks/test_hooks_io.py | 75 ++++++++++++++++++++++++++++++++++++++++++--
 3 files changed, 97 insertions(+), 6 deletions(-)
```

- `common.py` 加 `notify_pane()`。`ask_guard` 與 `notify` 依這個順序選通知的 pane：
  1. 環境變數 `NF_HOOK_NOTIFY_PANE`。
  2. 家目錄 `.config/omniplay/hooks.json` 的 `notify_pane`。
  3. `coordinator.json` 的 `pane`（原本的做法）。
- 檔案不存在、讀不到或格式錯誤時，用下一個來源。
- `ask_guard.py` 的訊息寫實際通知的 pane。
- 測試從 7 個加到 15 個。

## 檢查程序

1. 合併前確認 PR head 是 `58b3011f`，最新 review 的 head 也是它。分支的基底是新歷史。
2. 用 `git merge-tree` 確認和 main、PR #493 都沒有衝突。
3. pm 在 `3737f0b7` 列入目標任務後才合併。沒有用 `--force`。合併順序在 PR #493 之後。
4. 確認 PR 的 Actions 都通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 495`。
6. 合併後在主 tree 執行 `python3 -I tools/hooks/test_hooks_io.py`。
7. 確認本機沒有 `hooks.json`，也沒有設定 `NF_HOOK_NOTIFY_PANE`。

改動只有 `tools/`。`src`、`tests`、`cdm`、`Cargo.*` 沒有改，所以沒有執行 regress 與假資料實測。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| 單元測試 | 第 6 步 | `Ran 15 tests`，`OK`（合併前 7 個） |
| 本機設定 | 第 7 步 | 沒有 `hooks.json`，環境變數沒有設定。本機的通知照舊送到 coordinator |
| build、test、clippy | `tools/issue.py merge 495`（platform-merge） | 都通過。合計 passed 1125＋30＝1155，failed 0（和前次相同）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-495.log` |
| PR 的 Actions | `gh pr checks 495` | `linux` pass（5m38s），`windows` pass（1m53s） |
| 合併與 push | 同 build | `MERGED PR #495` 為 `a6fe508f`，已 push main。作者都是 `wusung`。issue #494 已關閉 |

## 其他

- 合併時 `lowload=1`（`load_max` 8.59）。
- 合併後，主 tree 上所有 agent 的 hook 立刻改用新版。
- swe 與 review 的 tab、worktree 在 home。platform 沒有關，也沒有刪除。
