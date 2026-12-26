# 測試報告：Y-SCROLL-PARITY

- **Issue／PR：** issue #863，PR #885（head `b417879b`）
- **Review：** PASS（PR #885，head `b417879b`）
- **合併 commit：** `1c8f4064`（`tools/issue.py merge 885`）
- **日期：** 2026-12-26

## 改動檔案

```
 docs/design/Y-SCROLL-PARITY.md                      |  65 ++++
 src/browse.rs                                       |  21 +-
 src/browse_youtube.rs                               | 758 ++++++++++++++++++++++++++++++++++++++--
 src/browse_youtube_watch.rs                         | 109 +++---
 tests/fixtures/browse/gen-youtube.py                |  10 +-
 tests/fixtures/browse/youtube-playlist-PLfake3.json | 102 ++++++
 tests/fixtures/browse/youtube-playlists.json        |   2 +-
 tests/fixtures/browse/youtube-watch-vid-001.json    |  84 +++++
8 files changed, 1050 insertions(+), 101 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `b417879b`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1803 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-885.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #885 (Y-SCROLL-PARITY) as 1c8f4064; pushed main` |
