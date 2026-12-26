# 測試報告：Y-OVERLAY-PLAY

- **Issue／PR：** issue #1008，PR #1013（head `c7ad1805`）
- **Review：** PASS（PR #1013，head `c7ad1805`）
- **合併 commit：** `7a5416cd`（`tools/issue.py merge 1013`）
- **日期：** 2026-12-26

## 改動檔案

```
 docs/design/Y-OVERLAY-PLAY.md |  160 ++++++
 docs/usage.md                 |   46 +-
 src/app_window.rs             |   17 -
 src/browse.rs                 | 1695 +++++++++++++++++++++++++++++++++++++------------------------
 src/browse_youtube.rs         |  125 ++++-
 src/browse_youtube_watch.rs   |    6 +-
 src/theme.rs                  |   15 +
 src/ui.rs                     |  250 ++++-----
 src/window_state.rs           |  267 ++++------
9 files changed, 1535 insertions(+), 1046 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `c7ad1805`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2028 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1013.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=5.76`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #1013 (Y-OVERLAY-PLAY) as 7a5416cd; pushed main` |
