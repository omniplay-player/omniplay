# 測試報告：Y-UI

- **Issue／PR：** issue #715，PR #716（head `b331b755`）
- **Review：** PASS（PR #716，head `b331b755`）
- **合併 commit：** `cab2358e`（`tools/issue.py merge 716`）
- **日期：** 2026-12-25

## 改動檔案

```
 docs/design/Y-UI.md                                 |  227 ++++++
 src/bin/omniplay/commands/browse.rs                 |   15 +-
 src/browse.rs                                       |  173 ++++-
 src/browse_home.rs                                  |   17 +-
 src/browse_nav.rs                                   |    5 +
 src/browse_youtube.rs                               | 1511 +++++++++++++++++++++++++++++++++++++++
 src/lib.rs                                          |    1 +
 src/theme.rs                                        |   74 ++
 tests/fixtures/browse/gen-youtube.py                |   64 ++
 tests/fixtures/browse/youtube-home.json             |  113 +++
 tests/fixtures/browse/youtube-more-home2.json       |   72 ++
 tests/fixtures/browse/youtube-more-search2.json     |   42 ++
 tests/fixtures/browse/youtube-playlist-PLfake1.json |   72 ++
 tests/fixtures/browse/youtube-playlist-PLfake2.json |   47 ++
 ...
19 files changed, 2775 insertions(+), 6 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `b331b755`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1532 passed，4 ignored，0 failed。log `docs/test-reports/.merge-PR-716.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #716 (Y-UI) as cab2358e; pushed main` |
