# 測試報告：TD-SABR-REQ-FIELDS2

- **Issue／PR：** issue #840，PR #841（head `c06d9a9c`）
- **Review：** PASS（PR #841，head `c06d9a9c`）
- **合併 commit：** `1770623e`（`tools/issue.py merge 841`）
- **日期：** 2026-12-25

## 改動檔案

```
 tools/sabr_req_fields.py      | 15 +++++++++++----
 tools/test_sabr_req_fields.py | 27 ++++++++++++++++++++++++---
2 files changed, 35 insertions(+), 7 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `c06d9a9c`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1724 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-841.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #841 (TD-SABR-REQ-FIELDS2) as 1770623e; pushed main` |
