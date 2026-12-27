# 測試報告：DEF-CSD-BAR-DOUBLE

- **Issue／PR：** issue #1152，PR #1162（head `a683efc7`）
- **Review：** PASS（PR #1162，head `a683efc7`）
- **合併 commit：** `b4a93dcc`（`tools/issue.py merge 1162`）
- **日期：** 2026-12-27

## 改動檔案

```
 src/app_window.rs | 44 ++++++++++++++++++++++++++++++++++++++++++--
 src/browse.rs     | 53 ++++++++++++++++++++++++++++++++++++++++++++++++++++-
2 files changed, 94 insertions(+), 3 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `a683efc7`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2314 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1162.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1162 (DEF-CSD-BAR-DOUBLE) as b4a93dcc; pushed main` |
