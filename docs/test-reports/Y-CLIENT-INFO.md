# 測試報告：Y-CLIENT-INFO

- **Issue／PR：** issue #717，PR #725（head `9b9fa4fd`）
- **Review：** PASS（PR #725，head `9b9fa4fd`）
- **合併 commit：** `162e759f`（`tools/issue.py merge 725`）
- **日期：** 2026-12-25

## 改動檔案

```
 src/bin/omniplay-ytbg/main.rs | 233 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++-----
 src/browse_youtube.rs         |  24 +++----
 src/youtube_bg.rs             | 120 +++++++++++++++++++++++++++++++-
 src/youtube_catalog.rs        | 154 +++++++++++++++++++++++------------------
4 files changed, 429 insertions(+), 102 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `9b9fa4fd`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1634 passed，7 ignored，0 failed。log `docs/test-reports/.merge-PR-725.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #725 (Y-CLIENT-INFO) as 162e759f; pushed main` |
