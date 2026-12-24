# 測試報告：UX-NAV-SVC-SWITCH

- **Issue／PR：** issue #581，PR #583（head `bcdbe5a8`，第 2 輪，衝突解法）
- **Review：** PASS（PR #583，head `bcdbe5a8`）
- **合併 commit：** `e6a5e406`（`tools/issue.py merge 583`）
- **日期：** 2026-12-24

## 改動檔案

```
 docs/design/UX-NAV-SVC-SWITCH.md 與 11 張設計截圖
 src/browse.rs, src/browse_feed.rs, src/browse_grid.rs, src/browse_home.rs
 src/browse_nav.rs, src/browse_switch.rs（新）, src/lib.rs, src/theme.rs
 19 files changed, 796 insertions(+), 26 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `bcdbe5a8`） | linux、windows 都 SUCCESS |
| build、test、clippy | 都通過。lib 1365 passed，4 ignored，0 failed。`omniplay` 執行檔 31 passed。log `docs/test-reports/.merge-PR-583.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #583 (UX-NAV-SVC-SWITCH) as e6a5e406; pushed main` |
