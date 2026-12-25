# 測試報告：DEF-YT-ADS-ROUTE

- **Issue／PR：** issue #801，PR #806（head `9440a364`）
- **Review：** PASS（PR #806，head `9440a364`）
- **合併 commit：** `8e8ab2be`（`tools/issue.py merge 806`）
- **日期：** 2026-12-25

## 改動檔案

```
 src/youtube_media.rs | 131 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++---
1 file changed, 126 insertions(+), 5 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `9440a364`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1666 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-806.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=9.69`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #806 (DEF-YT-ADS-ROUTE) as 8e8ab2be; pushed main` |
