# 測試報告：Y-ADS-BREAKS

- **Issue／PR：** issue #932，PR #933（head `f0b3edca`）
- **Review：** PASS（PR #933，head `f0b3edca`）
- **合併 commit：** `97f2c83a`（`tools/issue.py merge 933`）
- **日期：** 2026-12-26

## 改動檔案

```
 src/youtube_ads.rs  | 365 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++----
 src/youtube_play.rs | 411 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++-------
2 files changed, 719 insertions(+), 57 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `f0b3edca`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1889 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-933.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=10.94`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #933 (Y-ADS-BREAKS) as 97f2c83a; pushed main` |
