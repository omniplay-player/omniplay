# 測試報告：Y-ADS-SLOT-CONFIG

- **Issue／PR：** issue #930，PR #931（head `3422a2fe`）
- **Review：** PASS（PR #931，head `3422a2fe`）
- **合併 commit：** `6f16d97a`（`tools/issue.py merge 931`）
- **日期：** 2026-12-26

## 改動檔案

```
 src/youtube_ads.rs   | 189 +++++++++++++++++++++++++++++------
 src/youtube_media.rs | 379 ++++++++++++++++++++++++++++++++++++++++++++++++++++-------------------
 src/youtube_play.rs  | 255 +++++++++++++++++++++++-------------------------
3 files changed, 561 insertions(+), 262 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `3422a2fe`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1880 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-931.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=6.94`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #931 (Y-ADS-SLOT-CONFIG) as 6f16d97a; pushed main` |
