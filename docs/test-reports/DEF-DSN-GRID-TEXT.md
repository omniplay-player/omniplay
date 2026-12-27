# 測試報告：DEF-DSN-GRID-TEXT

- **Issue／PR：** issue #1157，PR #1166（head `851f3860`）
- **Review：** PASS（PR #1166，head `851f3860`）
- **合併 commit：** `f27b0b48`（`tools/issue.py merge 1166`）
- **日期：** 2026-12-27

## 改動檔案

```
 src/browse.rs      |  4 ++--
 src/browse_grid.rs | 24 +++++++++++++++++++++++-
2 files changed, 25 insertions(+), 3 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `851f3860`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2321 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1166.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1166 (DEF-DSN-GRID-TEXT) as f27b0b48; pushed main` |
