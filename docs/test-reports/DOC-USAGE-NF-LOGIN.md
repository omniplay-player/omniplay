# 測試報告：DOC-USAGE-NF-LOGIN

- **Issue／PR：** issue #949，PR #950（head `ac4319bf`）
- **Review：** PASS（PR #950，head `ac4319bf`）
- **合併 commit：** `514399b6`（`tools/issue.py merge 950`）
- **日期：** 2026-12-26

## 改動檔案

```
 docs/usage.md | 29 ++++++++++++++++++++++++-----
1 file changed, 24 insertions(+), 5 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `ac4319bf`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1899 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-950.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #950 (DOC-USAGE-NF-LOGIN) as 514399b6; pushed main` |
