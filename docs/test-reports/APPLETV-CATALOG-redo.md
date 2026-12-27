# 測試報告：APPLETV-CATALOG-redo

- **Issue／PR：** issue #1043，PR #1112（head `437b4ae6`）
- **Review：** PASS（PR #1112，head `437b4ae6`）
- **合併 commit：** `0203fc00`（`tools/issue.py merge 1112`）
- **日期：** 2026-12-27

## 改動檔案

```
 src/appletv_catalog.rs       | 10 +++++-----
 src/appletv_catalog/tests.rs | 49 +++++++++++++++++++++++++++++++++++++++++--------
2 files changed, 46 insertions(+), 13 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `437b4ae6`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2252 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1112.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1112 (APPLETV-CATALOG-redo) as 0203fc00; pushed main` |
