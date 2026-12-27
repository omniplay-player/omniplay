# 測試報告：DEF-ATV-SEARCH-EPOCH

- **Issue／PR：** issue #1144，PR #1145（head `daf7c4a0`）
- **Review：** PASS（PR #1145，head `daf7c4a0`）
- **合併 commit：** `efb53991`（`tools/issue.py merge 1145`）
- **日期：** 2026-12-27

## 改動檔案

```
 src/appletv_catalog.rs       |  35 ++++++++++++++---
 src/appletv_catalog/tests.rs | 131 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
2 files changed, 161 insertions(+), 5 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `daf7c4a0`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2311 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1145.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1145 (DEF-ATV-SEARCH-EPOCH) as efb53991; pushed main` |
