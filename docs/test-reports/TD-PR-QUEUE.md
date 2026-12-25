# 測試報告：TD-PR-QUEUE

- **Issue／PR：** issue #726，PR #728（head `dd544281`）
- **Review：** PASS（PR #728，head `dd544281`）
- **合併 commit：** `6064d2d1`（`tools/issue.py merge 728`）
- **日期：** 2026-12-25

## 改動檔案

```
 docs/workflow/issues.md |  14 +++++
 tools/issue.py          |  14 ++++-
 tools/pr_queue.py       | 214 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
 tools/test_pr_queue.py  | 214 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
4 files changed, 455 insertions(+), 1 deletion(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `dd544281`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1539 passed，4 ignored，0 failed。log `docs/test-reports/.merge-PR-728.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #728 (TD-PR-QUEUE) as 6064d2d1; pushed main` |
