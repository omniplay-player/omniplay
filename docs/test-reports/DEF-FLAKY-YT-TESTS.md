# 測試報告：DEF-FLAKY-YT-TESTS

- **Issue／PR：** issue #774，PR #775（head `2ec8dc72`）
- **Review：** PASS（PR #775，head `2ec8dc72`）
- **合併 commit：** `ecbec949`（`tools/issue.py merge 775`）
- **日期：** 2026-12-25

## 改動檔案

```
 src/youtube_ads.rs     | 11 ++++++++---
 src/youtube_catalog.rs | 16 ++++++++++++++--
2 files changed, 22 insertions(+), 5 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `2ec8dc72`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1648 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-775.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #775 (DEF-FLAKY-YT-TESTS) as ecbec949; pushed main` |
