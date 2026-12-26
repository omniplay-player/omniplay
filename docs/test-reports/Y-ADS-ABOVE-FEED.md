# 測試報告：Y-ADS-ABOVE-FEED

- **Issue／PR：** issue #962，PR #963（head `5c675015`）
- **Review：** PASS（PR #963，head `5c675015`）
- **合併 commit：** `0f9d2da0`（`tools/issue.py merge 963`）
- **日期：** 2026-12-26

## 改動檔案

```
 src/youtube_ads.rs  | 79 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++---
 src/youtube_play.rs | 52 +++++++++++++++++++++++++++++++++++++++++++++---
2 files changed, 125 insertions(+), 6 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `5c675015`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1929 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-963.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=8.93`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #963 (Y-ADS-ABOVE-FEED) as 0f9d2da0; pushed main` |
