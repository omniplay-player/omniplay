# 測試報告：Y-ADS-MIDROLL-BROWSE

- **Issue／PR：** issue #951，PR #970（head `f01fa7b1`）
- **Review：** PASS（PR #970，head `f01fa7b1`）
- **合併 commit：** `731af7c3`（`tools/issue.py merge 970`）
- **日期：** 2026-12-26

## 改動檔案

```
 docs/usage.md       |   2 +-
 src/browse.rs       | 549 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++---------
 src/youtube_ads.rs  |  46 +++++-
 src/youtube_open.rs | 533 +++++++++++++++++++++++++++++++++++++++++++++++++++++++--------------
 src/youtube_play.rs |  14 +-
5 files changed, 961 insertions(+), 183 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `f01fa7b1`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1954 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-970.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=7.85`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #970 (Y-ADS-MIDROLL-BROWSE) as 731af7c3; pushed main` |
