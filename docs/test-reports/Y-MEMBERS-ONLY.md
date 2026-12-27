# 測試報告：Y-MEMBERS-ONLY

- **Issue／PR：** issue #1070，PR #1074（head `04e261b8`）
- **Review：** PASS（PR #1074，head `04e261b8`）
- **合併 commit：** `7fede2ec`（`tools/issue.py merge 1074`）
- **日期：** 2026-12-27

## 改動檔案

```
 docs/usage.md                        |  17 +++++-
 src/bin/omniplay/commands/yt_play.rs |  16 ++++-
 src/browse.rs                        |   2 +-
 src/browse_youtube.rs                | 176 +++++++++++++++++++++++++++++++++++++++++++++++++++----
 src/browse_youtube_watch.rs          |  29 +++++++--
 src/settings.rs                      |  54 +++++++++++++++++
 src/youtube_catalog.rs               |  83 ++++++++++++++++++++------
 src/youtube_play.rs                  |  30 ++++++++++
8 files changed, 368 insertions(+), 39 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `04e261b8`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2176 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1074.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1074 (Y-MEMBERS-ONLY) as 7fede2ec; pushed main` |
