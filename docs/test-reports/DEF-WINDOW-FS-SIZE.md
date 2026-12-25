# 測試報告：DEF-WINDOW-FS-SIZE

- **Issue／PR：** issue #909，PR #917（head `9828bc64`）
- **Review：** PASS（PR #917，head `9828bc64`）
- **合併 commit：** `2e44c3a6`（`tools/issue.py merge 917`）
- **日期：** 2026-12-26

## 改動檔案

```
 docs/usage.md       |   1 +
 src/browse.rs       |   5 +-
 src/ui.rs           |  28 +++++++++
 src/window_state.rs | 247 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++---------------
4 files changed, 228 insertions(+), 53 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `9828bc64`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1858 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-917.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #917 (DEF-WINDOW-FS-SIZE) as 2e44c3a6; pushed main` |
