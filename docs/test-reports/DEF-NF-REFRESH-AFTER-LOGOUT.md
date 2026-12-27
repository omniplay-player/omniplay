# 測試報告：DEF-NF-REFRESH-AFTER-LOGOUT

- **Issue／PR：** issue #1097，PR #1100（head `f98bfe39`）
- **Review：** PASS（PR #1100，head `f98bfe39`）
- **合併 commit：** `67bc0539`（`tools/issue.py merge 1100`）
- **日期：** 2026-12-27

## 改動檔案

```
 src/netflix.rs | 148 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++------------
1 file changed, 126 insertions(+), 22 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `f98bfe39`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2213 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1100.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1100 (DEF-NF-REFRESH-AFTER-LOGOUT) as 67bc0539; pushed main` |
