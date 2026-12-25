# 測試報告：Y-ADS-REQ3

- **Issue／PR：** issue #854，PR #855（head `3ce0ee84`）
- **Review：** PASS（PR #855，head `3ce0ee84`）
- **合併 commit：** `530a630b`（`tools/issue.py merge 855`）
- **日期：** 2026-12-25

## 改動檔案

```
 proto/youtube/sabr.proto |  29 ++++++++++++++++++
 src/youtube_media.rs     | 112 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++--
 src/youtube_open.rs      |  13 ++++----
 src/youtube_play.rs      |  10 ++++++
 src/youtube_sabr.rs      |  48 +++++++++++++++++++++++++++++
5 files changed, 203 insertions(+), 9 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `3ce0ee84`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1757 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-855.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=7.89`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #855 (Y-ADS-REQ3) as 530a630b; pushed main` |
