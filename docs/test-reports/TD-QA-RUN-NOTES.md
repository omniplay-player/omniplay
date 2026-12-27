# 測試報告：TD-QA-RUN-NOTES

- **Issue／PR：** issue #1118，PR #1119（head `3fb2b910`）
- **Review：** PASS（PR #1119，head `3fb2b910`）
- **合併 commit：** `f8aa3acf`（`tools/issue.py merge 1119`）
- **日期：** 2026-12-27

## 改動檔案

```
 docs/process/autoflow.md |  2 +-
 tools/test_qa_run.py     | 12 ++++++++++++
2 files changed, 13 insertions(+), 1 deletion(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `3fb2b910`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2268 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1119.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1119 (TD-QA-RUN-NOTES) as f8aa3acf; pushed main` |
