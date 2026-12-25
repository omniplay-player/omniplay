# 測試報告：Y-ADS-PLAY-2A

- **Issue／PR：** issue #758，PR #765（head `7a329e24`）
- **Review：** PASS（PR #765，head `7a329e24`）
- **合併 commit：** `c2033b7d`（`tools/issue.py merge 765`）
- **日期：** 2026-12-25

## 改動檔案

```
 src/bin/omniplay/commands/play.rs    |   3 +-
 src/bin/omniplay/commands/yt_play.rs | 150 ++++++++++++++++-----
 src/browse.rs                        |   2 +
 src/ui.rs                            |  84 +++++++++++-
 src/userenv.rs                       |   2 +
 src/youtube_ads.rs                   |  95 +++++++++++++
 src/youtube_media.rs                 | 398 ++++++++++++++++++++++++++++++++++++++++++++++++++++---
 src/youtube_open.rs                  |   3 +
 src/youtube_play.rs                  | 216 ++++++++++++++++++++++++++++--
9 files changed, 885 insertions(+), 68 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `7a329e24`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1642 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-765.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=6.09`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #765 (Y-ADS-PLAY-2A) as c2033b7d; pushed main` |
