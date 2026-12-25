# 測試報告：TD-VERSION-RULE

- **Issue／PR：** issue #873，PR #883（head `209479cf`）
- **Review：** PASS（PR #883，head `209479cf`）
- **合併 commit：** `d83634a6`（`tools/issue.py merge 883`）
- **日期：** 2026-12-26

## 改動檔案

```
 AGENTS.md                |  1 +
 docs/workflow/release.md | 13 +++++++++++++
2 files changed, 14 insertions(+)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `209479cf`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1766 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-883.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #883 (TD-VERSION-RULE) as d83634a6; pushed main` |
