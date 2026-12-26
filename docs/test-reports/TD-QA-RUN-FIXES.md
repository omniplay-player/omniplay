# 測試報告：TD-QA-RUN-FIXES

- **Issue／PR：** issue #1103，PR #1105（head `e6ad4c68`）
- **Review：** PASS（PR #1105，head `e6ad4c68`）
- **合併 commit：** `1ce8d80c`（`tools/issue.py merge 1105`）
- **日期：** 2026-12-27

## 改動檔案

```
 docs/process/autoflow.md     |  2 +-
 tools/hooks/qa_guard.py      |  5 +++--
 tools/hooks/test_qa_guard.py | 15 +++++++++++++++
 tools/qa_run.py              | 46 ++++++++++++++++++++++++++++++++++++++--------
 tools/test_qa_run.py         | 52 +++++++++++++++++++++++++++++++++++++++++++++++-----
5 files changed, 104 insertions(+), 16 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `e6ad4c68`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2233 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1105.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1105 (TD-QA-RUN-FIXES) as 1ce8d80c; pushed main` |
