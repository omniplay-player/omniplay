# 測試報告：UX-SKIP-NF

- **Issue／PR：** issue #619，PR #622（分支 `UX-SKIP-NF`，head `c1bdffc1`）
- **Review：** PASS（head `c1bdffc1`）。高風險 PR，審查依據 lead 的審查重點 `wt/lead-build/r622.md`
- **合併 commit：** `53810fce`
- **版號線：** 0.20.0 目標任務。不 pick
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 src/bin/omniplay/commands/browse.rs      |  4 +--
 src/bin/omniplay/commands/disney_open.rs |  1 +
 src/bin/omniplay/commands/play.rs        | 11 +++---
 src/bin/omniplay/commands/test_hls.rs    |  1 +
 src/bin/omniplay/commands/test_play.rs   |  1 +
 src/browse.rs                            |  2 ++
 src/netflix.rs                           | 60 ++++++++++++++++++++++++++++++--
 src/nf_manifest_shape.rs                 | 34 +++++++++++++++---
 src/platform/windows/mfbrowse.rs         |  1 +
 src/trailer.rs                           |  1 +
 src/ui.rs                                |  8 +++++
 11 files changed, 111 insertions(+), 13 deletions(-)
```

- Netflix 片頭、片尾的略過按鈕。從 manifest 讀時間點。

## 檢查程序

1. 確認 PR head 是 `c1bdffc1`，最新 review 是 PASS，head 相同。用 `git merge-tree` 確認和 main 沒有衝突。
2. 確認 PR 的 Actions 都通過。目標任務行有 UX-SKIP-NF。
3. 經 `tools/lowload.sh --max 99 --hold 1`（決定 79）執行 `tools/issue.py merge 622`。
4. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 UX-REMIND-BILLBOARD 的 regress。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| PR 的 Actions | `gh pr checks 622` | `linux` pass（9m44s），`windows` pass（5m37s） |
| build、test、clippy | 第 3 步 | 都通過。lib passed 1355，bin passed 31，failed 0。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-622.log` |
| 合併與 push | 第 3 步 | `53810fce`，已 push main。作者都是 `wusung` |
| regress | 第 4 步 | `summary pass=16 diff=0`，`lowload=1`（`load_max` 81.24） |

## 其他

- 合併時 `lowload=1`（`load_max` 91.47）。
- 實際的略過按鈕由 qa 用 Netflix 實測。platform 不播 Netflix。已刪除 worktree `../wt/UX-SKIP-NF-swe-286/`，分支保留。
