# 測試報告：TD-CI-REGRESS-NOCDM

- **Issue／PR：** issue #634，PR #652（head `ae5a6023`）
- **Review：** PASS（PR #652，head `ae5a6023`）
- **合併 commit：** `f0a638f4`（`tools/issue.py merge 652`）
- **日期：** 2026-12-24

## 改動檔案

```
 docs/workflow/regress-ci.md | 138 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
1 file changed, 138 insertions(+)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `ae5a6023`） | linux SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1365 passed，4 ignored，0 failed。`omniplay` 執行檔 31 passed。log `docs/test-reports/.merge-PR-652.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #652 (TD-CI-REGRESS-NOCDM) as f0a638f4; pushed main` |
