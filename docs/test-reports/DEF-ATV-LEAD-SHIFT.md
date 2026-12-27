# 測試報告：DEF-ATV-LEAD-SHIFT

- **Issue／PR：** issue #1156，PR #1163（head `beca40a6`）
- **Review：** PASS（PR #1163，head `beca40a6`）
- **合併 commit：** `505d1843`（`tools/issue.py merge 1163`）
- **日期：** 2026-12-27

## 改動檔案

```
 src/engine.rs | 54 +++++++++++++++++++++++++++++++++++++++++++++++-------
1 file changed, 47 insertions(+), 7 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `beca40a6`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2316 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1163.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=5.86`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #1163 (DEF-ATV-LEAD-SHIFT) as 505d1843; pushed main` |
