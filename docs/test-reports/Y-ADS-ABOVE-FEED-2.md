# 測試報告：Y-ADS-ABOVE-FEED-2

- **Issue／PR：** issue #972，PR #973（head `bcbe59ed`）
- **Review：** PASS（PR #973，head `bcbe59ed`）
- **合併 commit：** `97a7add4`（`tools/issue.py merge 973`）
- **日期：** 2026-12-26

## 改動檔案

```
 src/youtube_ads.rs | 87 +++++++++++++++++++++++++++++++++++++++++++++++++++-----------------------
1 file changed, 60 insertions(+), 27 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `bcbe59ed`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1958 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-973.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=12.44`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #973 (Y-ADS-ABOVE-FEED-2) as 97a7add4; pushed main` |
