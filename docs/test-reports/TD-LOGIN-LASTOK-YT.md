# 測試報告：TD-LOGIN-LASTOK-YT

- **Issue／PR：** issue #843，PR #852（head `e06e6226`）
- **Review：** PASS（PR #852，head `e06e6226`）
- **合併 commit：** `61c52c21`（`tools/issue.py merge 852`）
- **日期：** 2026-12-25

## 改動檔案

```
 src/login_lastok.rs    | 23 +++++++++++++++++++++++
 src/youtube_catalog.rs | 42 +++++++++++++++++++++++++++++++++++++++---
2 files changed, 62 insertions(+), 3 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `e06e6226`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1744 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-852.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #852 (TD-LOGIN-LASTOK-YT) as 61c52c21; pushed main` |
