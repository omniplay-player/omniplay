# 測試報告：DEF-ATV-KEY-DIAG2

- **Issue／PR：** issue #1106，PR #1108（head `3c9ed635`）
- **Review：** PASS（PR #1108，head `3c9ed635`）
- **合併 commit：** `9eb2f744`（`tools/issue.py merge 1108`）
- **日期：** 2026-12-27

## 改動檔案

```
 src/engine.rs | 162 ++++++++++++++++++++++++++++++++++++++++++++++++++++--------
 src/mp4.rs    | 209 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
2 files changed, 352 insertions(+), 19 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `3c9ed635`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2236 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1108.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=6.88`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #1108 (DEF-ATV-KEY-DIAG2) as 9eb2f744; pushed main` |
