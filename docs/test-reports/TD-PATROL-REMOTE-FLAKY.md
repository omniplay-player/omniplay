# 測試報告：TD-PATROL-REMOTE-FLAKY

- **Issue／PR：** issue #956，PR #957（head `607e17a1`）
- **Review：** PASS（PR #957，head `607e17a1`）
- **合併 commit：** `c10e244c`（`tools/issue.py merge 957`）
- **日期：** 2026-12-26

## 改動檔案

```
 docs/workflow/hooks.md |   4 ++-
 tools/patrol.py        |  63 ++++++++++++++++++++++++++++++------
 tools/test_patrol.py   | 120 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
3 files changed, 176 insertions(+), 11 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `607e17a1`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1918 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-957.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #957 (TD-PATROL-REMOTE-FLAKY) as c10e244c; pushed main` |
