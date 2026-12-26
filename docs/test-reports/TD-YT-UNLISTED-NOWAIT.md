# 測試報告：TD-YT-UNLISTED-NOWAIT

- **Issue／PR：** issue #971，PR #987（head `3e20b3b6`）
- **Review：** PASS（PR #987，head `3e20b3b6`）
- **合併 commit：** `76bb8ec1`（`tools/issue.py merge 987`）
- **日期：** 2026-12-26

## 改動檔案

```
 src/youtube_ads.rs   |  58 ++---------
 src/youtube_media.rs | 388 +++++++++++++++++++----------------------------------------------------
 src/youtube_open.rs  |   4 +-
 src/youtube_play.rs  |  59 ++++-------
4 files changed, 132 insertions(+), 377 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `3e20b3b6`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1990 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-987.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=6.67`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #987 (TD-YT-UNLISTED-NOWAIT) as 76bb8ec1; pushed main` |
