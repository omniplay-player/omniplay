# 測試報告：TD-HOOK-GUARD-FOLLOWUP

- **Issue／PR：** issue #532，PR #535（分支 `TD-HOOK-GUARD-FOLLOWUP`，head `28d96be7`）
- **Review：** PASS（head `28d96be7`）
- **合併 commit：** `56b5b4cf`（`tools/issue.py merge 535`）
- **版號線：** 0.20.0 目標任務。不 pick 到 `release/v0.19.0`
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 tools/hooks/display_guard.py      |  85 ++++++++++++-
 tools/hooks/test_display_guard.py | 250 ++++++++++++++++++++++++++++++++++++++
 2 files changed, 329 insertions(+), 6 deletions(-)
```

- 只改 hook 與它的測試（決定 165 的後續）。不改執行檔。

## 檢查程序

1. 合併前確認 PR head 是 `28d96be7`，最新 review 的 head 也是它。用 `git merge-tree` 確認和 main 沒有衝突。
2. 0.20.0 的目標任務行有 TD-HOOK-GUARD-FOLLOWUP。沒有用 `--force`。
3. 等 PR 的 Actions 通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 535`。合併前先把最新 main 合進分支，再 build、test。
5. 合併後在主 tree 執行 `tools/hooks/` 的 3 個測試檔，用 `python3 -I -B`。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 535`（platform-merge） | 都通過。lib passed 1284，bin passed 30，failed 0。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-535.log` |
| hook 的測試 | 第 5 步 | `test_display_guard.py`：`Ran 117 tests`，`OK`。`test_hooks_io.py`：`Ran 23 tests`，`OK`。`test_rm_guard.py`：`Ran 5 tests`，`OK` |
| PR 的 Actions | `gh pr checks 535` | `linux` pass（7m46s），`windows` pass（4m15s） |
| 合併與 push | 同 build | `MERGED PR #535` 為 `56b5b4cf`，已 push main。作者都是 `wusung` |

## 其他

- 合併時 `lowload=0`（`load_max` 34.44）。build、test、clippy 仍然通過。
- 只改工具，沒有執行 regress 與 `browse --fake` 比對。
- home 的任務，主 tree 這邊沒有 worktree。
