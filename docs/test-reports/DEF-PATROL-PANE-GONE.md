# 測試報告：DEF-PATROL-PANE-GONE

- **Issue／PR：** issue #837，PR #838（head `80b88191`）
- **Review：** PASS（PR #838，head `80b88191`）
- **合併 commit：** `45520291`（`tools/issue.py merge 838`）
- **日期：** 2026-12-25

## 改動檔案

```
 tools/patrol.py      |  9 ++++++++-
 tools/test_patrol.py | 28 ++++++++++++++++++++++++++++
2 files changed, 36 insertions(+), 1 deletion(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `80b88191`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1695 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-838.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #838 (DEF-PATROL-PANE-GONE) as 45520291; pushed main` |
