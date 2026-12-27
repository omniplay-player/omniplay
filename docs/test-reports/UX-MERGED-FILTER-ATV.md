# 測試報告：UX-MERGED-FILTER-ATV

- **Issue／PR：** issue #1122，PR #1125（head `bad93f6f`）
- **Review：** PASS（PR #1125，head `bad93f6f`）
- **合併 commit：** `66ce5284`（`tools/issue.py merge 1125`）
- **日期：** 2026-12-27

## 改動檔案

```
 docs/usage.md      |   8 ++---
 src/browse.rs      | 126 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++----------
 src/browse_home.rs |  21 ++++++++++---
 src/merge.rs       |  52 +++++++++++++++++++++++-------
4 files changed, 172 insertions(+), 35 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `bad93f6f`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2274 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1125.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1125 (UX-MERGED-FILTER-ATV) as 66ce5284; pushed main` |
