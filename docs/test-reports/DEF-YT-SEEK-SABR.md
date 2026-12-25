# 測試報告：DEF-YT-SEEK-SABR

- **Issue／PR：** issue #733，PR #738（head `9b5fa138`）
- **Review：** PASS（PR #738，head `9b5fa138`）
- **合併 commit：** `d883aa65`（`tools/issue.py merge 738`）
- **日期：** 2026-12-25

## 改動檔案

```
 src/bin/omniplay/commands/yt_play.rs |  63 ++++++++++++++--
 src/engine.rs                        |  12 ++-
 src/nfsource.rs                      |   8 ++
 src/youtube_media.rs                 | 225 ++++++++++++++++++++++++++++++++++++++++++++++++++++---
4 files changed, 290 insertions(+), 18 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `9b5fa138`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1602 passed，6 ignored，0 failed。log `docs/test-reports/.merge-PR-738.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=54.70`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #738 (DEF-YT-SEEK-SABR) as d883aa65; pushed main` |
