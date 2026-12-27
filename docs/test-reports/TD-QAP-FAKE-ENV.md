# 測試報告：TD-QAP-FAKE-ENV

- **Issue／PR：** issue #1130，PR #1131（head `e08112d0`）
- **Review：** PASS（PR #1131，head `e08112d0`）
- **合併 commit：** `a08c903e`（`tools/issue.py merge 1131`）
- **日期：** 2026-12-27

## 改動檔案

```
 docs/workflow/hooks.md       |  4 ++++
 tools/hooks/qa_guard.py      | 24 +++++++++++++++++++----
 tools/hooks/test_qa_guard.py | 68 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
 tools/qa_run.py              | 10 +++++++++-
4 files changed, 101 insertions(+), 5 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `e08112d0`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2275 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1131.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1131 (TD-QAP-FAKE-ENV) as a08c903e; pushed main` |
