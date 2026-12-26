# 測試報告：Y-HOME-STYLE

- **Issue／PR：** issue #1023，PR #1033（head `8322ed6c`）
- **Review：** PASS（PR #1033，head `8322ed6c`）
- **合併 commit：** `4fb81f0c`（`tools/issue.py merge 1033`）
- **日期：** 2026-12-27

## 改動檔案

```
 docs/design/Y-HOME-STYLE.md                   |  106 ++++
 src/browse.rs                                 |    8 +-
 src/browse_youtube.rs                         | 1360 +++++++++++++++++++++++++++++----------------
 src/browse_youtube_channel.rs                 |    2 +-
 src/browse_youtube_watch.rs                   |    4 +-
 src/youtube_catalog.rs                        |   51 +-
 tests/fixtures/browse/gen-youtube.py          |   18 +-
 tests/fixtures/browse/youtube-chips.json      |  335 +++++++----
 tests/fixtures/browse/youtube-home.json       |   33 +-
 tests/fixtures/browse/youtube-more-home2.json |   24 +-
10 files changed, 1319 insertions(+), 622 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `8322ed6c`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2104 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1033.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1033 (Y-HOME-STYLE) as 4fb81f0c; pushed main` |
