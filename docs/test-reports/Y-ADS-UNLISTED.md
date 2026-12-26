# 測試報告：Y-ADS-UNLISTED

- **Issue／PR：** issue #871，PR #959（head `70194381`）
- **Review：** PASS（PR #959，head `70194381`）
- **合併 commit：** `3561ec6a`（`tools/issue.py merge 959`）
- **日期：** 2026-12-26

## 改動檔案

```
 src/youtube_ads.rs   |  60 +++++++++-
 src/youtube_media.rs | 435 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++-------
 src/youtube_open.rs  |  13 ++-
 src/youtube_play.rs  | 110 +++++++++++++++++-
4 files changed, 562 insertions(+), 56 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `70194381`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1942 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-959.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=14.03`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #959 (Y-ADS-UNLISTED) as 3561ec6a; pushed main` |
