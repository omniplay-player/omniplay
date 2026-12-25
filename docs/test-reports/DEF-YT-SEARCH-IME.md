# 測試報告：DEF-YT-SEARCH-IME

- **Issue／PR：** issue #825，PR #832（head `af076d2d`）
- **Review：** PASS（PR #832，head `af076d2d`）
- **合併 commit：** `c9e0755a`（`tools/issue.py merge 832`）
- **日期：** 2026-12-25

## 改動檔案

```
 src/browse_home.rs    | 26 ++++++++++++++++++++++++++
 src/browse_youtube.rs | 67 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++--
 tools/headless.sh     | 25 +++++++++++++++++++++++--
3 files changed, 114 insertions(+), 4 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `af076d2d`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1724 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-832.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #832 (DEF-YT-SEARCH-IME) as c9e0755a; pushed main` |
