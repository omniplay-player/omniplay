# 測試報告：Y-AUTOPLAY-NEXT

- **Issue／PR：** issue #797，PR #813（head `9b0caee1`）
- **Review：** PASS（PR #813，head `9b0caee1`）
- **合併 commit：** `c855f64e`（`tools/issue.py merge 813`）
- **日期：** 2026-12-25

## 改動檔案

```
 src/browse.rs                                    |   7 +++
 src/browse_youtube.rs                            | 117 ++++++++++++++++++++++++++++++++++++++++---
 src/browse_youtube_watch.rs                      |  40 +++++++++++++--
 src/youtube_catalog.rs                           |  93 +++++++++++++++++++++++++++++++++-
 tests/fixtures/browse/youtube-watch-vid-090.json |  25 +++++++++
 tests/fixtures/browse/youtube-watch-vid-091.json |  25 +++++++++
 tests/fixtures/browse/youtube-watch-vid-092.json |  25 +++++++++
7 files changed, 319 insertions(+), 13 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `9b0caee1`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1681 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-813.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #813 (Y-AUTOPLAY-NEXT) as c855f64e; pushed main` |
