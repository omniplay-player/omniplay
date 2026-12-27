# 測試報告：TD-ATV-UPNEXT-FIXTURE

- **Issue／PR：** issue #1154，PR #1165（head `a83dd110`）
- **Review：** PASS（PR #1165，head `a83dd110`）
- **合併 commit：** `5ee7d91a`（`tools/issue.py merge 1165`）
- **日期：** 2026-12-27

## 改動檔案

```
 src/appletv_catalog.rs       | 13 ++++++++++---
 src/appletv_catalog/tests.rs | 50 ++++++++++++++++++++++++++++++++++++++++++++++++--
2 files changed, 58 insertions(+), 5 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `a83dd110`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2318 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1165.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1165 (TD-ATV-UPNEXT-FIXTURE) as 5ee7d91a; pushed main` |
