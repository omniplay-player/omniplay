# 測試報告：R-APPLETV

- **Issue／PR：** issue #1024，PR #1030（head `5df417e4`）
- **Review：** PASS（PR #1030，head `5df417e4`）
- **合併 commit：** `edb1ae98`（`tools/issue.py merge 1030`）
- **日期：** 2026-12-27

## 改動檔案

```
 docs/research/R-APPLETV.md | 388 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
1 file changed, 388 insertions(+)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `5df417e4`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2084 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1030.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1030 (R-APPLETV) as edb1ae98; pushed main` |
