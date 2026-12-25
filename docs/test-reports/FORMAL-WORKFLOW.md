# 測試報告：FORMAL-WORKFLOW

- **Issue／PR：** issue #902，PR #908（head `fbd9cbfe`）
- **Review：** PASS（PR #908，head `fbd9cbfe`）
- **合併 commit：** `986abd1e`（`tools/issue.py merge 908`）
- **日期：** 2026-12-26

## 改動檔案

```
 docs/formal/workflow.cfg |  32 ++++++
 docs/formal/workflow.md  | 169 ++++++++++++++++++++++++++++++
 docs/formal/workflow.tla | 372 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
3 files changed, 573 insertions(+)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `fbd9cbfe`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1828 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-908.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #908 (FORMAL-WORKFLOW) as 986abd1e; pushed main` |
