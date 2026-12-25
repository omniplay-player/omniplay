# 測試報告：DEF-YTBG-BINDINGS

- **Issue／PR：** issue #719，PR #720（head `6c69c8b6`）
- **Review：** PASS（PR #720，head `6c69c8b6`）
- **合併 commit：** `4e76054e`（`tools/issue.py merge 720`）
- **日期：** 2026-12-25

## 改動檔案

```
 src/bin/omniplay-ytbg/main.rs | 151 +++++++++++++++++++++++++++++++++++++++++++++++++++++---------
 src/youtube_play.rs           |  50 ++++++++++++++++++---
2 files changed, 173 insertions(+), 28 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `6c69c8b6`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1570 passed，6 ignored，0 failed。log `docs/test-reports/.merge-PR-720.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #720 (DEF-YTBG-BINDINGS) as 4e76054e; pushed main` |
