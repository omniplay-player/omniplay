# 測試報告：DOC-USAGE-WIN-LOGIN

- **Issue／PR：** issue #946，PR #947（head `7e621cb3`）
- **Review：** PASS（PR #947，head `7e621cb3`）
- **合併 commit：** `d6020d9f`（`tools/issue.py merge 947`）
- **日期：** 2026-12-26

## 改動檔案

```
 docs/usage.md | 2 +-
1 file changed, 1 insertion(+), 1 deletion(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `7e621cb3`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1899 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-947.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #947 (DOC-USAGE-WIN-LOGIN) as d6020d9f; pushed main` |
