# 測試報告：TD-HOOK-RMDIR

- **Issue／PR：** issue #599，PR #603（分支 `TD-HOOK-RMDIR`，head `3ccf3c5a`）
- **Review：** PASS（head `3ccf3c5a`）。高風險 PR，審查依據 lead 的審查重點 `wt/lead-build/r603.md`
- **合併 commit：** `ba084e4b`
- **版號線：** 0.20.0 目標任務。不 pick
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 tools/hooks/rm_guard.py      | 8 ++++----
 tools/hooks/test_rm_guard.py | 8 +++++++-
 2 files changed, 11 insertions(+), 5 deletions(-)
```

- `rm` 變數路徑 hook（決定 177）也檢查 `rmdir`。

## 檢查程序

決定 186（`docs/process/autoflow.md` 第 4.2 節）：只改 `tools/` 的 PR 不跑 `cargo build`、`cargo test`、`tools/regress.sh`。

1. 確認 PR head 是 `3ccf3c5a`，最新 review 是 PASS，head 相同。用 `git merge-tree` 確認和 main 沒有衝突。
2. 確認改動只在 `tools/`。目標任務行有 TD-HOOK-RMDIR。
3. 確認 PR 的 Actions 都通過。
4. 在暫時的 worktree 把分支合進 main，執行改動的 Python 測試。
5. 在主 tree 合併（`Merge branch 'TD-HOOK-RMDIR'`），檢查作者與本機路徑後 push。
6. 合併後在主 tree 執行 `tools/hooks/` 的 3 個測試檔。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| PR 的 Actions | `gh pr checks 603` | `linux` pass（7m19s），`windows` pass（6m2s） |
| 暫時合併的測試 | 第 4 步 | `test_rm_guard.py`：`Ran 5 tests`，`OK` |
| 合併後的 hook 測試 | 第 6 步 | `test_display_guard.py` 117 個 `OK`，`test_hooks_io.py` 23 個 `OK`，`test_rm_guard.py` 5 個 `OK` |
| 合併與 push | 第 5 步 | `ba084e4b`，已 push main。作者都是 `wusung`。GitHub 的 PR 狀態是 MERGED，issue #599 已關閉 |

## 其他

- 沒有執行 cargo 與 regress（決定 186）。
- py 任務，作者的 worktree `TD-HOOK-RMDIR-swe-278` 由 platform 刪除。
