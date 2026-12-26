# 測試報告：DEF-ATV-REFRESH-FIXES

- **Issue／PR：** issue #1109，PR #1113（head `58298bf4`）
- **Review：** PASS（PR #1113，head `58298bf4`）
- **合併 commit：** `d12d0c5d`（`tools/issue.py merge 1113`）
- **日期：** 2026-12-27

## 改動檔案

```
 src/appletv_login.rs   | 198 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++----------
 src/browse_accounts.rs |  55 ++++++++++++++-----
2 files changed, 213 insertions(+), 40 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `58298bf4`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2257 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1113.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1113 (DEF-ATV-REFRESH-FIXES) as d12d0c5d; pushed main` |
