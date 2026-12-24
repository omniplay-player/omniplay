# 測試報告：TD-DSN-TOKEN-SELFWRITE

- **Issue／PR：** issue #607，PR #610（分支 `TD-DSN-TOKEN-SELFWRITE`，head `83bbdbb2`）
- **Review：** PASS（head `83bbdbb2`）。高風險 PR，審查依據 lead 的審查重點 `wt/lead-build/r610.md`
- **合併 commit：** `68ba359d`
- **版號線：** 0.20.0 目標任務。不 pick
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 src/browse_profile.rs | 24 ++++++++++++++++++++++++
 src/browse_relogin.rs | 38 ++++++++++++++++++++++++++++++++++++++
 src/disney_auth.rs    | 16 ++++++++++++++++
 3 files changed, 78 insertions(+)
```

- `save_login` 記下本程序寫入登入資料檔後的 mtime。browse 的 2 個監看在 mtime 和這個值相同時，不當成外部重新登入。只比對 mtime，不讀檔案內容。

## 檢查程序

1. 確認 PR head 是 `83bbdbb2`，最新 review 是 PASS，head 相同。用 `git merge-tree` 確認和 main 沒有衝突。
2. 確認 PR 的 Actions 都通過。目標任務行有 TD-DSN-TOKEN-SELFWRITE。
3. 經 `tools/lowload.sh --max 99 --hold 1`（決定 79）執行 `tools/issue.py merge 610`。
4. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 UX-REMIND 機械式合併的 regress。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| PR 的 Actions | `gh pr checks 610` | `linux` pass（8m15s），`windows` pass（5m53s） |
| build、test、clippy | 第 3 步 | 都通過。lib passed 1350，bin passed 31，failed 0。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-610.log` |
| 合併與 push | 第 3 步 | `68ba359d`，已 push main。作者都是 `wusung` |
| regress | 第 4 步 | `summary pass=16 diff=0`，`lowload=1`（`load_max` 68.15） |

## 其他

- 合併時 `lowload=0`（`load_max` 188.27）。build、test、clippy 仍然通過。
- 實際的登入資料更新由 qa 實測。已刪除 worktree `../wt/TD-DSN-TOKEN-SELFWRITE-swe-281/`，分支保留。
