# 測試報告：TD-NF-MANIFEST-LOG

- **Issue／PR：** issue #586，PR #593（分支 `TD-NF-MANIFEST-LOG`，head `44222c97`）
- **Review：** 第 2 輪 PASS（head `44222c97`）。高風險 PR，審查依據 lead 的審查重點 `wt/lead-build/r593.md`
- **合併 commit：** `4ac3de72`
- **版號線：** 0.20.0 目標任務。不 pick
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 src/lib.rs               |   1 +
 src/netflix.rs           |   3 +
 src/nf_manifest_shape.rs | 205 +++++++++++++++++++++++++++++++++++++++++++++++
 3 files changed, 209 insertions(+)
```

- 正片 manifest 取得後印 1 次結構 log：只印路徑、型別與數字。路徑段只留 `[A-Za-z0-9_-]`，每段最多 40 字元，其他字元改成 `?`，整條最多 200 字元。

## 檢查程序

1. 確認 PR head 是 `44222c97`，最新 review 是 PASS，head 相同。用 `git merge-tree` 確認和 main 沒有衝突。
2. 確認 PR 的 Actions 都通過。目標任務行有 TD-NF-MANIFEST-LOG。
3. 經 `tools/lowload.sh --max 99 --hold 1`（決定 79）執行 `tools/issue.py merge 593`。
4. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 TD-DEV-PROFILE-SIZE 的 regress。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| PR 的 Actions | `gh pr checks 593` | `linux` pass（7m59s），`windows` pass（6m29s） |
| build、test、clippy | 第 3 步 | 都通過。lib passed 1337，bin passed 31，failed 0。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-593.log` |
| 合併與 push | 第 3 步 | `4ac3de72`，已 push main。作者都是 `wusung` |
| regress | 第 4 步 | `summary pass=16 diff=0`，`lowload=1`（`load_max` 75.99） |

## 其他

- 合併時 `lowload=0`（`load_max` 124.87）。build、test、clippy 仍然通過。
- 實際 manifest 的 log 由 qa 實測。platform 不播 Netflix。已刪除 worktree `../wt/TD-NF-MANIFEST-LOG-swe-272/`，分支保留。
