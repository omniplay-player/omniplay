# 測試報告：Y-ADS-BREAK-PARAMS

- **Issue／PR：** issue #938，PR #940（head `a9adf368`）
- **Review：** PASS（PR #940，head `a9adf368`）
- **合併 commit：** `9972c0d6`（`tools/issue.py merge 940`）
- **日期：** 2026-12-26

## 改動檔案

```
 src/youtube_ads.rs  | 290 ++++++++++++++++++++++++++++++++++++++++++++++++++++--------------------
 src/youtube_play.rs | 199 ++++++++++++++++++++++++++++++++-----------------
2 files changed, 341 insertions(+), 148 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `a9adf368`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1899 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-940.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=35.11`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #940 (Y-ADS-BREAK-PARAMS) as 9972c0d6; pushed main` |
