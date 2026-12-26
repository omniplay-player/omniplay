# 測試報告：TD-NFLEASE-RETURN-CHECK

- **Issue／PR：** issue #913，PR #916（head `225e7089`）
- **Review：** PASS（PR #916，head `225e7089`）
- **合併 commit：** `afd9bfe7`（`tools/issue.py merge 916`）
- **日期：** 2026-12-26

## 改動檔案

```
 tools/nflease.py      | 23 ++++++++++++++----
 tools/test_nflease.py | 91 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
2 files changed, 109 insertions(+), 5 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `225e7089`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1830 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-916.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #916 (TD-NFLEASE-RETURN-CHECK) as afd9bfe7; pushed main` |
