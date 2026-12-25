# 測試報告：DEF-WIN-PKG-DEMO

- **Issue／PR：** issue #687，PR #693（head `0c491625`）
- **Review：** PASS（PR #693，head `0c491625`）
- **合併 commit：** `cb761d43`（`tools/issue.py merge 693`）
- **日期：** 2026-12-25

## 改動檔案

```
 .github/workflows/build.yml | 8 +++++++-
1 file changed, 7 insertions(+), 1 deletion(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `0c491625`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1425 passed，4 ignored，0 failed。`omniplay` 執行檔 31 passed。log `docs/test-reports/.merge-PR-693.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #693 (DEF-WIN-PKG-DEMO) as cb761d43; pushed main` |
