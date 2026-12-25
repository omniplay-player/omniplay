# 測試報告：TD-MERGE-GROUP

- **Issue／PR：** issue #661，PR #663（head `ee388a6b`）
- **Review：** PASS（PR #663，head `ee388a6b`）
- **合併 commit：** `3c7ad86b`（`tools/issue.py merge 663`）
- **日期：** 2026-12-24

## 改動檔案

```
 .github/workflows/build.yml | 3 ++-
1 file changed, 2 insertions(+), 1 deletion(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `ee388a6b`） | linux SUCCESS，arch SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1370 passed，4 ignored，0 failed。`omniplay` 執行檔 31 passed。log `docs/test-reports/.merge-PR-663.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #663 (TD-MERGE-GROUP) as 3c7ad86b; pushed main` |
