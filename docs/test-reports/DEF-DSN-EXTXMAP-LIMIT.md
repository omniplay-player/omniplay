# 測試報告：DEF-DSN-EXTXMAP-LIMIT

- **Issue／PR：** issue #591，PR #597（head `b32de1c6`）
- **Review：** PASS（PR #597，head `b32de1c6`）
- **合併 commit：** `04ceecee`（`tools/issue.py merge 597`）
- **日期：** 2026-12-24

## 改動檔案

```
 src/engine.rs | 42 +++++++++++++++++++++++++++++++++++++++++-
1 file changed, 41 insertions(+), 1 deletion(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `b32de1c6`） | linux SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1378 passed，4 ignored，0 failed。`omniplay` 執行檔 31 passed。log `docs/test-reports/.merge-PR-597.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=48.06`，`lowload=1`，依決定 79 採用 |
| 合併與 push | `MERGED PR #597 (DEF-DSN-EXTXMAP-LIMIT) as 04ceecee; pushed main` |
