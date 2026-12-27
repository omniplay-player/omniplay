# 測試報告：TD-QAP-EVIDENCE

- **Issue／PR：** issue #1146，PR #1160（head `15ac56cd`）
- **Review：** PASS（PR #1160，head `15ac56cd`）
- **合併 commit：** `b6edf27a`（`tools/issue.py merge 1160`）
- **日期：** 2026-12-27

## 改動檔案

```
 tools/qa_run.py      |  2 +-
 tools/test_qa_run.py | 10 ++++++++++
2 files changed, 11 insertions(+), 1 deletion(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `15ac56cd`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2312 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1160.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1160 (TD-QAP-EVIDENCE) as b6edf27a; pushed main` |
