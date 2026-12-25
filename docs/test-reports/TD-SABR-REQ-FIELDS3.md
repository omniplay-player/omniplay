# 測試報告：TD-SABR-REQ-FIELDS3

- **Issue／PR：** issue #847，PR #848（head `7383d87b`）
- **Review：** PASS（PR #848，head `7383d87b`）
- **合併 commit：** `b09481f3`（`tools/issue.py merge 848`）
- **日期：** 2026-12-25

## 改動檔案

```
 tools/sabr_req_fields.py      | 26 +++++++++++++++++++++++++-
 tools/test_sabr_req_fields.py | 21 +++++++++++++++++++++
2 files changed, 46 insertions(+), 1 deletion(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `7383d87b`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1739 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-848.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #848 (TD-SABR-REQ-FIELDS3) as b09481f3; pushed main` |
