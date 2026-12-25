# 測試報告：TD-YT-LOAD-TIME

- **Issue／PR：** issue #859，PR #862（head `836e5f13`）
- **Review：** PASS（PR #862，head `836e5f13`）
- **合併 commit：** `c7bbd12c`（`tools/issue.py merge 862`）
- **日期：** 2026-12-25

## 改動檔案

```
 src/browse_youtube.rs  | 46 ++++++++++++++++++++++++++++++++++++-
 src/youtube_catalog.rs | 86 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++-----
2 files changed, 125 insertions(+), 7 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `836e5f13`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1759 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-862.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #862 (TD-YT-LOAD-TIME) as c7bbd12c; pushed main` |
