# 測試報告：TD-PR-QUEUE-RISK

- **Issue／PR：** issue #740，PR #743（head `cfca73a6`）
- **Review：** PASS（PR #743，head `cfca73a6`）
- **合併 commit：** `10c5ba59`（`tools/issue.py merge 743`）
- **日期：** 2026-12-25

## 改動檔案

```
 tools/pr_queue.py      |  9 ++++++++-
 tools/test_pr_queue.py | 27 +++++++++++++++++++++++++++
2 files changed, 35 insertions(+), 1 deletion(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `cfca73a6`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1539 passed，4 ignored，0 failed。log `docs/test-reports/.merge-PR-743.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #743 (TD-PR-QUEUE-RISK) as 10c5ba59; pushed main` |
