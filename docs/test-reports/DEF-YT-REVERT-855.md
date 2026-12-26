# 測試報告：DEF-YT-REVERT-855

- **Issue／PR：** issue #880，PR #882（head `968de135`）
- **Review：** PASS（PR #882，head `968de135`）
- **合併 commit：** `54045310`（`tools/issue.py merge 882`）
- **日期：** 2026-12-25

## 改動檔案

```
 proto/youtube/sabr.proto |  29 ------------------
 src/youtube_media.rs     | 112 ++-----------------------------------------------------------------
 src/youtube_open.rs      |  13 ++++----
 src/youtube_play.rs      |  10 ------
 src/youtube_sabr.rs      |  48 -----------------------------
5 files changed, 9 insertions(+), 203 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `968de135`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1758 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-882.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=21.52`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #882 (DEF-YT-REVERT-855) as 54045310; pushed main` |
