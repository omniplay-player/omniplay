# 測試報告：Y-ADS-RELOAD

- **Issue／PR：** issue #925，PR #927（head `72ce7b78`）
- **Review：** PASS（PR #927，head `72ce7b78`）
- **合併 commit：** `8bc85294`（`tools/issue.py merge 927`）
- **日期：** 2026-12-26

## 改動檔案

```
 src/bin/omniplay/commands/yt_play.rs |  25 +++++-
 src/ui.rs                            |  17 +++-
 src/youtube_ads.rs                   |  72 ++++++++++++++++
 src/youtube_media.rs                 | 258 ++++++++++++++++++++++++++++++++++++++++++++++---------
 src/youtube_play.rs                  | 237 +++++++++++++++++++++++++++++++++++++++++++++++---
 src/youtube_sabr.rs                  |  34 ++++++--
6 files changed, 579 insertions(+), 64 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `72ce7b78`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1872 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-927.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=30.73`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #927 (Y-ADS-RELOAD) as 8bc85294; pushed main` |
