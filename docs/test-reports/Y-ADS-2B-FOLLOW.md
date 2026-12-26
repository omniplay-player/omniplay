# 測試報告：Y-ADS-2B-FOLLOW

- **Issue／PR：** issue #878，PR #975（head `e1fc0adf`）
- **Review：** PASS（PR #975，head `e1fc0adf`）
- **合併 commit：** `20b28701`（`tools/issue.py merge 975`）
- **日期：** 2026-12-26

## 改動檔案

```
 src/bin/omniplay/commands/yt_play.rs |  49 ++++++++++-
 src/browse.rs                        |  78 +++++++++++++++++-
 src/ui.rs                            |  77 +++++++++++++++++-
 src/youtube_ads.rs                   | 243 +++++++++++++++++++++++++++++++++++++++++++++++--------
 src/youtube_play.rs                  |  75 ++++++++++++++++-
5 files changed, 482 insertions(+), 40 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `e1fc0adf`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1968 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-975.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=16.34`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #975 (Y-ADS-2B-FOLLOW) as 20b28701; pushed main` |
