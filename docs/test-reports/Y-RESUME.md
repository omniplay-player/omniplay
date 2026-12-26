# 測試報告：Y-RESUME

- **Issue／PR：** issue #798，PR #851（head `032425f6`）
- **Review：** PASS（PR #851，head `032425f6`）
- **合併 commit：** `15268fd3`（`tools/issue.py merge 851`）
- **日期：** 2026-12-25

## 改動檔案

```
 src/browse.rs               |  2 +-
 src/browse_youtube.rs       | 20 +++++++++++++++++++-
 src/browse_youtube_watch.rs | 39 ++++++++++++++++++++++++++++++++++++---
 src/theme.rs                |  4 ++++
 src/youtube_catalog.rs      | 34 ++++++++++++++++++++++++++++++----
 src/youtube_play.rs         | 25 +++++++++++++++++++++++++
6 files changed, 115 insertions(+), 9 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `032425f6`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1748 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-851.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=20.75`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #851 (Y-RESUME) as 15268fd3; pushed main` |
