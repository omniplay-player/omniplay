# 測試報告：DEF-YT-HALT-ALIGN

- **Issue／PR：** issue #1150，PR #1164（head `8cc9eec2`）
- **Review：** PASS（PR #1164，head `8cc9eec2`）
- **合併 commit：** `50de7f6d`（`tools/issue.py merge 1164`）
- **日期：** 2026-12-27

## 改動檔案

```
 src/browse_youtube.rs | 98 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++---
1 file changed, 94 insertions(+), 4 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `8cc9eec2`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2320 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1164.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1164 (DEF-YT-HALT-ALIGN) as 50de7f6d; pushed main` |
