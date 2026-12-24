# 測試報告：TD-HOOK-GUARD-HERESTR

- **Issue／PR：** issue #571，PR #580（分支 `TD-HOOK-GUARD-HERESTR`，head `9f03a69d`）
- **Review：** PASS（head `9f03a69d`）。高風險 PR（`tools/hooks/`），審查依據 lead 的審查重點 `wt/lead-build/r580.md`
- **合併 commit：** `134e0df8`
- **版號線：** 0.20.0 目標任務（pm 補列）。不 pick
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 tools/hooks/display_guard.py      | 153 ++++++++++++++++++++++++++++++++++----
 tools/hooks/test_display_guard.py |  41 ++++++++++
 2 files changed, 178 insertions(+), 16 deletions(-)
```

## 檢查程序

決定 186 與 191（`docs/process/autoflow.md` 第 4.2、4.4 節）：只改 `tools/` 的 PR 不跑 `cargo build`、`cargo test`、`tools/regress.sh`。測試結果看 PR 的 CI。

1. 確認 PR head 是 `9f03a69d`，最新 review 是 PASS，head 相同。用 `git merge-tree` 確認和 main 沒有衝突。
2. 確認改動只在 `tools/`。目標任務行有 TD-HOOK-GUARD-HERESTR。
3. 確認 PR 的 Actions 都通過。
4. 在暫時的 worktree 把分支合進 main，執行改動的 Python 測試。
5. 在主 tree 合併，檢查作者與本機路徑後 push。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| PR 的 Actions | `gh pr checks 580` | `linux` pass（8m9s），`windows` pass（7m25s） |
| 暫時合併的測試 | `tools/hooks/test_display_guard.py` | `Ran 120 tests`，`OK` |
| 合併與 push | 第 5 步 | `134e0df8`，已 push main。作者都是 `wusung` |
