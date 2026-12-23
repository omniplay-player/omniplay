# 測試報告：TD-PLAYER-LEASE

- **Issue／PR：** issue #533，PR #536（head `ac9f9de7`）
- **Review：** PASS（lead，head `ac9f9de7`，只有文件）
- **合併 commit：** `dda388dd`（`tools/issue.py merge 536`）
- **版號線：** v0.17.0（pm 在 `bd460d83` 列入目標任務）。研究紀錄，只合併到 main
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 docs/design/TD-PLAYER-LEASE.md | 192 +++++++++++++++++++++++++++++++++++++++++
 1 file changed, 192 insertions(+)
```

- 只有設計文件。依決定 172，本任務不實作。backlog 是 Closed。

## 檢查程序

1. 合併前確認 PR head 是 `ac9f9de7`，最新 review 的 head 也是它。用 `git merge-tree` 確認和 main 沒有衝突。
2. 本任務在 0.17.0 目標任務中（`bd460d83`）。沒有用 `--force`。
3. 等 PR 的 Actions 通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 536`。
5. 只有文件，不執行 regress，不比對執行檔。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 536`（platform-merge） | 都通過。合計 passed 1163＋31＝1194，failed 0（和前次相同）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-536.log` |
| PR 的 Actions | `gh pr checks 536` | `linux` pass（8m33s），`windows` pass（5m14s） |
| 合併與 push | 同 build | `MERGED PR #536` 為 `dda388dd`，已 push main。作者都是 `wusung`。issue #533 已關閉 |

## 其他

- 合併時 `lowload=1`（`load_max` 15.27）。
- 不需要 qa 實測（pm：backlog 已是 Closed）。
- 已刪除 worktree `../wt/TD-PLAYER-LEASE-design-251/`，分支保留。
