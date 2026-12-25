# 測試報告：UX-SKIP-RECAP-NF

- **Issue／PR：** issue #649，PR #662（head `6e5d8b22`）
- **Review：** PASS（PR #662，head `6e5d8b22`）
- **合併 commit：** `00b61331`（`tools/issue.py merge 662`）
- **日期：** 2026-12-24

## 改動檔案

```
 docs/design/UX-SKIP-RECAP-NF.md                 |  37 ++++++
 docs/usage.md                                   |   9 ++
 src/bin/omniplay/commands/browse.rs             |   4 +-
 src/bin/omniplay/commands/disney_open.rs        |   1 +
 src/bin/omniplay/commands/play.rs               |  11 +-
 src/bin/omniplay/commands/test_hls.rs           |   1 +
 src/bin/omniplay/commands/test_play.rs          |   1 +
 src/browse.rs                                   |  56 +++++++--
 src/browse_details.rs                           |   2 +-
 src/catalog.rs                                  |  12 ++
 src/disney_catalog.rs                           |   2 +
 src/netflix.rs                                  |  57 ++++++++-
 src/platform/windows/mfbrowse.rs                |   1 +
 src/player_next.rs                              |  16 +--
 ...
19 files changed, 401 insertions(+), 118 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `6e5d8b22`） | linux SUCCESS，arch SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1377 passed，4 ignored，0 failed。`omniplay` 執行檔 31 passed。log `docs/test-reports/.merge-PR-662.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #662 (UX-SKIP-RECAP-NF) as 00b61331; pushed main` |
