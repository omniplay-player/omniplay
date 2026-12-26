# 測試報告：TD-YT-FAKE-WATCH

- **Issue／PR：** issue #991，PR #994（head `c33fd4c9`）
- **Review：** PASS（PR #994，head `c33fd4c9`）
- **合併 commit：** `c7428347`（`tools/issue.py merge 994`）
- **日期：** 2026-12-26

## 改動檔案

```
 docs/design/TD-YT-FAKE-WATCH/watch.png            | Bin 0 -> 555441 bytes
 tests/fixtures/browse/gen-youtube.py              |  75 ++++++++++++++++++++++++++++-------
 tests/fixtures/browse/youtube-comments-c1.json    |  27 ++++++++-----
 tests/fixtures/browse/youtube-comments-c1new.json |  88 ++++++++++++++++++++++++++++++++++++++++++
 tests/fixtures/browse/youtube-comments-c2.json    |  12 ++++--
 tests/fixtures/browse/youtube-comments-c3.json    |  12 ++++--
 tests/fixtures/browse/youtube-comments-c3new.json |  30 ++++++++++++++
 tests/fixtures/browse/youtube-watch-default.json  |  24 +++++++++++-
 tests/fixtures/browse/youtube-watch-vid-001.json  |  37 +++++++++++++++---
 tests/fixtures/browse/youtube-watch-vid-002.json  |  11 +++++-
10 files changed, 278 insertions(+), 38 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `c33fd4c9`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1990 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-994.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #994 (TD-YT-FAKE-WATCH) as c7428347; pushed main` |
