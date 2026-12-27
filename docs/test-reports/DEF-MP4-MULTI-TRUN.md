# 測試報告：DEF-MP4-MULTI-TRUN

- **Issue／PR：** issue #1128，PR #1132（head `fd19e321`）
- **Review：** PASS（PR #1132，head `fd19e321`）
- **合併 commit：** `3fdce1f5`（`tools/issue.py merge 1132`）
- **日期：** 2026-12-27

## 改動檔案

```
 src/mp4.rs | 140 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++---------------
1 file changed, 114 insertions(+), 26 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `fd19e321`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2291 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1132.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=6.25`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #1132 (DEF-MP4-MULTI-TRUN) as 3fdce1f5; pushed main` |
