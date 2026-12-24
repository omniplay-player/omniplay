# 測試報告：TD-HOOK-RM-VAR-FIX

- **Issue／PR：** issue #584，PR #587（分支 `TD-HOOK-RM-VAR-FIX`，head `0733c66e`）
- **Review：** PASS（head `0733c66e`）。高風險 PR，審查依據 lead 的審查重點 `wt/lead-build/r587.md`
- **合併 commit：** `8cbf21a1`
- **版號線：** 0.20.0 目標任務。不 pick
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 tools/hooks/rm_guard.py      | 24 +++++++++++++++++-------
 tools/hooks/test_rm_guard.py | 17 ++++++++++-------
 2 files changed, 27 insertions(+), 14 deletions(-)
```

- 修正 `rm` 變數路徑 hook（決定 177）的判斷與建議文字。

## 檢查程序

決定 186（`docs/process/autoflow.md` 第 4.2 節）：只改 `tools/` 的 PR 不跑 `cargo build`、`cargo test`、`tools/regress.sh`。

1. 確認 PR head 是 `0733c66e`，最新 review 是 PASS，head 相同。用 `git merge-tree` 確認和 main 沒有衝突。
2. 確認改動只在 `tools/`。目標任務行有 TD-HOOK-RM-VAR-FIX。
3. 確認 PR 的 Actions 都通過。
4. 在暫時的 worktree 把分支合進 main，執行改動的 Python 測試。
5. 在主 tree 合併（`Merge branch 'TD-HOOK-RM-VAR-FIX'`），檢查作者與本機路徑後 push。
6. 合併後在主 tree 執行 `tools/hooks/` 的 3 個測試檔。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| PR 的 Actions | `gh pr checks 587` | `linux` pass（8m31s），`windows` pass（6m33s） |
| 暫時合併的測試 | 第 4 步 | `test_rm_guard.py`：`Ran 5 tests`，`OK` |
| 合併後的 hook 測試 | 第 6 步 | `test_display_guard.py` 117 個 `OK`，`test_hooks_io.py` 23 個 `OK`，`test_rm_guard.py` 5 個 `OK` |
| 合併與 push | 第 5 步 | `8cbf21a1`，已 push main。作者都是 `wusung`。GitHub 的 PR 狀態是 MERGED，issue #584 已關閉 |

## 其他

- 沒有執行 cargo 與 regress（決定 186）。
- py 任務，作者的 worktree `TD-HOOK-RM-VAR-FIX-swe-271` 由 platform 刪除。
