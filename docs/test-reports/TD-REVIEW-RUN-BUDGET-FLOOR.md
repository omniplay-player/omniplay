# 測試報告：TD-REVIEW-RUN-BUDGET-FLOOR

- **Issue／PR：** issue #1063，PR #1064（head `a3c91741`）
- **Review：** PASS（PR #1064，head `a3c91741`）
- **合併 commit：** `cf65c1a1`（`tools/issue.py merge 1064`）
- **日期：** 2026-12-27

## 改動檔案

```
 docs/process/autoflow.md |  2 +-
 tools/review_run.py      | 38 +++++++++++++++++++++++++++++++-------
 tools/test_review_run.py | 47 +++++++++++++++++++++++++++++++++++++++++++++--
3 files changed, 77 insertions(+), 10 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `a3c91741`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2158 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1064.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1064 (TD-REVIEW-RUN-BUDGET-FLOOR) as cf65c1a1; pushed main` |
