# 測試報告：UX-RATING-NF

- **Issue／PR：** issue #589，PR #605（head `8e1ce33f`）
- **Review：** PASS（PR #605，head `8e1ce33f`）
- **合併 commit：** `ed10a463`（`tools/issue.py merge 605`）
- **日期：** 2026-12-24

## 改動檔案

```
 docs/usage.md                       |   1 +
 src/bin/omniplay/commands/browse.rs |  14 ++++
 src/browse.rs                       |  75 +++++++++++++++---
 src/browse_details.rs               |  67 ++++++++++++++--
 src/browse_home.rs                  | 235 +++++++++++++++++++++++++++++++++++++++++++++++++++-----
 src/catalog.rs                      | 143 +++++++++++++++++++++++++++++++++-
 src/netdelay.rs                     |   9 +++
 src/service.rs                      |  15 ++++
 src/trailer.rs                      |   2 +
9 files changed, 521 insertions(+), 40 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `8e1ce33f`） | linux SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1394 passed，4 ignored，0 failed。`omniplay` 執行檔 31 passed。log `docs/test-reports/.merge-PR-605.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #605 (UX-RATING-NF) as ed10a463; pushed main` |
