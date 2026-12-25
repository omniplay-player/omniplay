# 測試報告：Y-ADS-PLAY

- **Issue／PR：** issue #737，PR #757（head `4ed90724`）
- **Review：** PASS（PR #757，head `4ed90724`）
- **合併 commit：** `1b9a7762`（`tools/issue.py merge 757`）
- **日期：** 2026-12-25

## 改動檔案

```
 src/lib.rs          |   1 +
 src/youtube_ads.rs  | 780 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
 src/youtube_play.rs |   5 +
3 files changed, 786 insertions(+)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `4ed90724`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1632 passed，7 ignored，0 failed。log `docs/test-reports/.merge-PR-757.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=3.10`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #757 (Y-ADS-PLAY) as 1b9a7762; pushed main` |
