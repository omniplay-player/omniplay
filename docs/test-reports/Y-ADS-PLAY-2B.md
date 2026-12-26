# 測試報告：Y-ADS-PLAY-2B

- **Issue／PR：** issue #759，PR #869（head `a8f86fe7`）
- **Review：** PASS（PR #869，head `a8f86fe7`）
- **合併 commit：** `f80684d9`（`tools/issue.py merge 869`）
- **日期：** 2026-12-26

## 改動檔案

```
 docs/usage.md                            |   7 +-
 src/bin/omniplay/commands/browse.rs      |   4 +-
 src/bin/omniplay/commands/disney_open.rs |   4 +-
 src/bin/omniplay/commands/play.rs        |   4 +-
 src/bin/omniplay/commands/yt_play.rs     |  27 +++++--
 src/browse.rs                            | 204 ++++++++++++++++++++++++++++++++++++++++++++++++---
 src/player_bar.rs                        | 171 ++++++++++++++++++++++++++++++++++++------
 src/player_keys.rs                       |   2 +-
 src/player_menu.rs                       |   7 +-
 src/player_skip.rs                       | 104 +++++++++++++++++++++++++-
 src/theme.rs                             |   8 ++
 src/trailer.rs                           |   6 +-
 src/ui.rs                                |  80 +++++++++++++++++---
 src/userenv.rs                           |   2 -
 ...
18 files changed, 711 insertions(+), 102 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `a8f86fe7`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1906 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-869.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=20.10`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #869 (Y-ADS-PLAY-2B) as f80684d9; pushed main` |
