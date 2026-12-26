# 測試報告：Y-ADS-ABOVE-FEED-LOG

- **Issue／PR：** issue #966，PR #967（head `53473914`）
- **Review：** PASS（PR #967，head `53473914`）
- **合併 commit：** `6c5bc247`（`tools/issue.py merge 967`）
- **日期：** 2026-12-26

## 改動檔案

```
 src/youtube_ads.rs | 139 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++------
1 file changed, 128 insertions(+), 11 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `53473914`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1944 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-967.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #967 (Y-ADS-ABOVE-FEED-LOG) as 6c5bc247; pushed main` |
