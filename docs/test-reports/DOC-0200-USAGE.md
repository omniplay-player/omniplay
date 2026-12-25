# 測試報告：DOC-0200-USAGE

- **Issue／PR：** issue #674，PR #681（head `a3625e59`）
- **Review：** PASS（PR #681，head `a3625e59`）
- **合併 commit：** `77a4b8d0`（`tools/issue.py merge 681`）
- **日期：** 2026-12-25

## 改動檔案

```
 docs/usage.md | 23 +++++++++++++++++++++++
1 file changed, 23 insertions(+)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `a3625e59`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1602 passed，6 ignored，0 failed。log `docs/test-reports/.merge-PR-681.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #681 (DOC-0200-USAGE) as 77a4b8d0; pushed main` |
