# 測試報告：Y-ADS-MIDROLL

- **Issue／PR：** issue #864，PR #955（head `9c444b55`）
- **Review：** PASS（PR #955，head `9c444b55`）
- **合併 commit：** `57dfbc13`（`tools/issue.py merge 955`）
- **日期：** 2026-12-26

## 改動檔案

```
 docs/usage.md                        |  11 +-
 src/bin/omniplay/commands/play.rs    |   2 +-
 src/bin/omniplay/commands/yt_play.rs | 402 +++++++++++++++++++++++++++++---
 src/ui.rs                            |  46 +++-
 src/youtube_ads.rs                   | 454 ++++++++++++++++++++++++++++++++----
 src/youtube_media.rs                 | 140 ++++++++---
 src/youtube_play.rs                  | 692 ++++++++++++++++++++++++++++++++++++++++++++++++++-----
7 files changed, 1578 insertions(+), 169 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `9c444b55`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1918 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-955.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=11.04`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #955 (Y-ADS-MIDROLL) as 57dfbc13; pushed main` |
