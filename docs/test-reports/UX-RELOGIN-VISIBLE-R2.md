# 測試報告：UX-RELOGIN-VISIBLE-R2

- **Issue／PR：** issue #565，PR #623（head `6e001a34`）
- **Review：** PASS（PR #623，head `6e001a34`）
- **合併 commit：** `63dc754e`（`tools/issue.py merge 623`）
- **日期：** 2026-12-24

## 改動檔案

```
 docs/design/UX-RELOGIN-VISIBLE.md                   |   2 ++
 docs/design/UX-RELOGIN-VISIBLE/last-bar-focus.png   | Bin 0 -> 74485 bytes
 docs/design/UX-RELOGIN-VISIBLE/last-bar-relogin.png | Bin 0 -> 64201 bytes
 src/browse.rs                                       |  46 +++++++++++++++++++++++++++++++++++++++-
 src/browse_home.rs                                  |  32 ++++++++++++++++++++++++++--
5 files changed, 77 insertions(+), 3 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `6e001a34`） | linux SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1388 passed，4 ignored，0 failed。`omniplay` 執行檔 31 passed。log `docs/test-reports/.merge-PR-623.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #623 (UX-RELOGIN-VISIBLE-R2) as 63dc754e; pushed main` |
