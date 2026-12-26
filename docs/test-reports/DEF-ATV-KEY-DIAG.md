# 測試報告：DEF-ATV-KEY-DIAG

- **Issue／PR：** issue #1096，PR #1098（head `031d356c`）
- **Review：** PASS（PR #1098，head `031d356c`）
- **合併 commit：** `c12d99f9`（`tools/issue.py merge 1098`）
- **日期：** 2026-12-27

## 改動檔案

```
 src/engine.rs | 127 ++++++++++++++++++++++++++++++++++++++++++++++++++-
 src/mp4.rs    | 195 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++-----
2 files changed, 309 insertions(+), 13 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `031d356c`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2211 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1098.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=8.40`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #1098 (DEF-ATV-KEY-DIAG) as c12d99f9; pushed main` |
