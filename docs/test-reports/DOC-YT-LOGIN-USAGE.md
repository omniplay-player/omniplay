# 測試報告：DOC-YT-LOGIN-USAGE

- **Issue／PR：** issue #823，PR #839（head `98f10ad4`）
- **Review：** PASS（PR #839，head `98f10ad4`）
- **合併 commit：** `7468ddca`（`tools/issue.py merge 839`）
- **日期：** 2026-12-25

## 改動檔案

```
 docs/usage.md | 28 +++++++++++++++++++++-------
1 file changed, 21 insertions(+), 7 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `98f10ad4`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1706 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-839.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #839 (DOC-YT-LOGIN-USAGE) as 7468ddca; pushed main` |
