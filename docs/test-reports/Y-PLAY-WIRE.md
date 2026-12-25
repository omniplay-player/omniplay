# 測試報告：Y-PLAY-WIRE

- **Issue／PR：** issue #709，PR #713（head `8b591034`）
- **Review：** PASS（PR #713，head `8b591034`）
- **合併 commit：** `67f4c454`（`tools/issue.py merge 713`）
- **日期：** 2026-12-25

## 改動檔案

```
 docs/usage.md                        |  14 +-
 src/bin/omniplay/commands/mod.rs     |   2 +-
 src/bin/omniplay/commands/yt_play.rs |  83 ++++++++++--
 src/youtube_bg.rs                    |  38 +++++-
 src/youtube_media.rs                 |  36 ++---
 src/youtube_play.rs                  | 407 ++++++++++++++++++++++++++++++++++++++++++++++++++++++-
6 files changed, 530 insertions(+), 50 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `8b591034`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1569 passed，5 ignored，0 failed。log `docs/test-reports/.merge-PR-713.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=6.16`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #713 (Y-PLAY-WIRE) as 67f4c454; pushed main` |
