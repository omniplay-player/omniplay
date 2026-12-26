# 測試報告：Y-HOME-CHIPS

- **Issue／PR：** issue #892，PR #901（head `ea0399c0`）
- **Review：** PASS（PR #901，head `ea0399c0`）
- **合併 commit：** `60af0cac`（`tools/issue.py merge 901`）
- **日期：** 2026-12-26

## 改動檔案

```
 docs/design/Y-HOME-CHIPS.md                    |  95 +++++
 src/browse_youtube.rs                          | 774 ++++++++++++++++++++++++++++++++---
 src/theme.rs                                   |  18 +
 src/youtube_catalog.rs                         | 146 ++++++-
 tests/fixtures/browse/gen-youtube.py           |  14 +-
 tests/fixtures/browse/youtube-chips.json       | 993 +++++++++++++++++++++++++++++++++++++++++++++
 tests/fixtures/browse/youtube-home.json        |  82 ++++
 tests/fixtures/browse/youtube-more-chip2b.json |  38 ++
8 files changed, 2103 insertions(+), 57 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `ea0399c0`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1828 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-901.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #901 (Y-HOME-CHIPS) as 60af0cac; pushed main` |
