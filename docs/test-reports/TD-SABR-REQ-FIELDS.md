# 測試報告：TD-SABR-REQ-FIELDS

- **Issue／PR：** issue #807，PR #808（head `19333289`）
- **Review：** PASS（PR #808，head `19333289`）
- **合併 commit：** `68ea5bb3`（`tools/issue.py merge 808`）
- **日期：** 2026-12-25

## 改動檔案

```
 tools/sabr_req_fields.py      | 143 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
 tools/test_sabr_req_fields.py |  97 ++++++++++++++++++++++++++++++++++++++++++
2 files changed, 240 insertions(+)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `19333289`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1666 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-808.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #808 (TD-SABR-REQ-FIELDS) as 68ea5bb3; pushed main` |
