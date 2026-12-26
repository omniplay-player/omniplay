# 測試報告：Y-PLAYLIST-MEMBERS

- **Issue／PR：** issue #1094，PR #1101（head `76ffd123`）
- **Review：** PASS（PR #1101，head `76ffd123`）
- **合併 commit：** `2544d0ef`（`tools/issue.py merge 1101`）
- **日期：** 2026-12-27

## 改動檔案

```
 src/browse.rs                                       | 57 ++++++++++++++++++----------
 src/browse_youtube.rs                               | 39 ++++++++++++++++---
 src/browse_youtube_watch.rs                         | 13 ++++---
 src/youtube_catalog.rs                              | 84 +++++++++++++++++++++++++++++++----------
 src/youtube_open.rs                                 |  5 ++-
 tests/fixtures/browse/gen-youtube.py                | 10 ++++-
 tests/fixtures/browse/youtube-playlist-PLfake1.json |  9 +++--
 tests/fixtures/browse/youtube-watch-vid-050.json    | 48 +++++++++++++++++++++++
 tests/fixtures/browse/youtube-watch-vid-053.json    | 48 +++++++++++++++++++++++
 tests/fixtures/browse/youtube-watch-vid-054.json    | 48 +++++++++++++++++++++++
 tests/fixtures/browse/youtube-watch-vid-055.json    | 48 +++++++++++++++++++++++
 tests/fixtures/browse/youtube-watch-vid-056.json    | 48 +++++++++++++++++++++++
12 files changed, 401 insertions(+), 56 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `76ffd123`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2216 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1101.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1101 (Y-PLAYLIST-MEMBERS) as 2544d0ef; pushed main` |
