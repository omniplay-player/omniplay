# 測試報告：DSN-LOGIN-PROFILE

- **Issue／PR：** issue #818，PR #827（head `ddbe7f23`）
- **Review：** PASS（PR #827，head `ddbe7f23`）
- **合併 commit：** `9492d543`（`tools/issue.py merge 827`）
- **日期：** 2026-12-25

## 改動檔案

```
 src/disney_login_browser.rs | 192 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++---
1 file changed, 185 insertions(+), 7 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `ddbe7f23`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1687 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-827.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #827 (DSN-LOGIN-PROFILE) as 9492d543; pushed main` |
