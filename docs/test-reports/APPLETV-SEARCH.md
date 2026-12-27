# 測試報告：APPLETV-SEARCH

- **Issue／PR：** issue #1045，PR #1116（head `f176715a`）
- **Review：** PASS（PR #1116，head `f176715a`）
- **合併 commit：** `48d391c4`（`tools/issue.py merge 1116`）
- **日期：** 2026-12-27

## 改動檔案

```
 docs/usage.md                |   2 +-
 src/appletv_catalog.rs       |  83 ++++++++++++++++++++++++++++++++++++------------
 src/appletv_catalog/tests.rs | 109 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++-
 src/browse.rs                |  43 ++++++++++++++++++++++---
4 files changed, 210 insertions(+), 27 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `f176715a`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2261 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1116.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1116 (APPLETV-SEARCH) as 48d391c4; pushed main` |
