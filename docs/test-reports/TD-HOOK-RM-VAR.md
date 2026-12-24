# 測試報告：TD-HOOK-RM-VAR

- **Issue／PR：** issue #551，PR #553（head `1d0dbd5d`）
- **Review：** PASS（head `1d0dbd5d`）
- **合併 commit：** `9c0f0c1b`（`tools/issue.py merge 553`）
- **版號線：** v0.19.0（pm 在 `4dd337ef` 列入目標任務）。只合併到 main
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 .claude/settings.json        |   9 ++++
 docs/workflow/hooks.md       |   1 +
 tools/hooks/rm_guard.py      | 109 +++++++++++++++++++++++++++++++++++++++++++
 tools/hooks/test_rm_guard.py |  73 +++++++++++++++++++++++++++++
 4 files changed, 192 insertions(+)
```

- 新的 `PreToolUse` hook `rm_guard.py`：`rm` 的路徑有沒加 `:?` 的變數時擋下，並說明改寫方式。
- 只改工具與 hook 設定，不改執行檔。合併後對所有 agent 生效。

## 檢查程序

1. 合併前確認 PR head 是 `1d0dbd5d`，最新 review 的 head 也是它。用 `git merge-tree` 確認和 main 沒有衝突。
2. 本任務在 0.19.0 目標任務中（`4dd337ef`）。沒有用 `--force`。
3. 合併前在 PR head 的暫時 worktree 執行 3 個 hook 測試（issue #551 的合併條件）。PR head 已含當時的 main。
4. 等 PR 的 Actions 通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 553`。
6. 合併後在主 tree 再執行 3 個 hook 測試。用 `jq` 確認 `.claude/settings.json` 是合法的 JSON。
7. 把 2 個指令餵給 `rm_guard.py`：`rm -rf $S/x` 與 `rm -rf "${S:?}"/x`。
8. 只改工具，不執行 regress。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 553`（platform-merge） | 都通過。合計 passed 1220＋31＝1251，failed 0（和前次相同）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-553.log` |
| hook 測試（合併前、合併後） | 第 3、6 步 | 2 次都是 `test_rm_guard.py` Ran 5 OK，`test_display_guard.py` Ran 98 OK，`test_hooks_io.py` Ran 23 OK |
| settings.json | 第 6 步 | `jq` 讀取成功。`PreToolUse` 有 3 項：`AskUserQuestion`、`Bash|PowerShell`、`Bash`（新的 `rm_guard`） |
| hook 的判定 | 第 7 步 | `rm -rf $S/x` 回 `permissionDecision: deny` 與改寫說明。`rm -rf "${S:?}"/x` 沒有輸出（放行） |
| PR 的 Actions | `gh pr checks 553` | `linux` pass（7m52s），`windows` pass（4m15s） |
| 合併與 push | 同 build | `MERGED PR #553` 為 `9c0f0c1b`，已 push main。作者都是 `wusung`。issue #551 已關閉 |

## 其他

- 合併時 `lowload=0`（`load_max` 30.13）。build、test、clippy 仍然通過。
- 出現誤擋時，在 issue #551 留言並通知 lead。
- 已刪除 worktree `../wt/TD-HOOK-RM-VAR-swe-257/`，分支保留。
