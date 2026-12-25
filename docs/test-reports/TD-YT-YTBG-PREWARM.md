# 測試報告：TD-YT-YTBG-PREWARM

- **Issue／PR：** issue #879，PR #881（head `59f39475`）
- **Review：** PASS（PR #881，head `59f39475`）
- **合併 commit：** `5a7b3ad9`（`tools/issue.py merge 881`）
- **日期：** 2026-12-26

## 改動檔案

```
 src/bin/omniplay-ytbg/main.rs | 72 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++-------
 src/browse_youtube.rs         | 26 ++++++++++++++++++++++-
 src/youtube_catalog.rs        | 25 ++++++++++++++++++++++
3 files changed, 114 insertions(+), 9 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `59f39475`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1766 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-881.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #881 (TD-YT-YTBG-PREWARM) as 5a7b3ad9; pushed main` |
