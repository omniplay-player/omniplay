# 測試報告：TD-FLAKY-EVENTS-PARAMS

- **Issue／PR：** issue #1038，PR #1040（head `896724a9`）
- **Review：** PASS（PR #1040，head `896724a9`）
- **合併 commit：** `db1bf8d7`（`tools/issue.py merge 1040`）
- **日期：** 2026-12-27

## 改動檔案

```
 src/events.rs | 23 ++++++++++++++++++++---
1 file changed, 20 insertions(+), 3 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `896724a9`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2105 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1040.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1040 (TD-FLAKY-EVENTS-PARAMS) as db1bf8d7; pushed main` |
