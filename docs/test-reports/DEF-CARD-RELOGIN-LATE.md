# 測試報告：DEF-CARD-RELOGIN-LATE

- **Issue／PR：** issue #704，PR #710（head `32836af9`）
- **Review：** PASS（PR #710，head `32836af9`）
- **合併 commit：** `392cb9ee`（`tools/issue.py merge 710`）
- **日期：** 2026-12-25

## 改動檔案

```
 src/browse.rs | 48 +++++++++++++++++++++++++++++++++++++++++++++---
1 file changed, 45 insertions(+), 3 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `32836af9`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1447 passed，4 ignored，0 failed。log `docs/test-reports/.merge-PR-710.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #710 (DEF-CARD-RELOGIN-LATE) as 392cb9ee; pushed main` |
