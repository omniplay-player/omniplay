# 測試報告：Y-HOTKEYS

- **Issue／PR：** issue #891，PR #896（head `43a75e94`）
- **Review：** PASS（PR #896，head `43a75e94`）
- **合併 commit：** `6d83fac3`（`tools/issue.py merge 896`）
- **日期：** 2026-12-26

## 改動檔案

```
 docs/design/Y-HOTKEYS.md             | 130 ++++++++++++++++++
 docs/design/Y-HOTKEYS/speed.png      | Bin 0 -> 600371 bytes
 docs/usage.md                        |  28 +++-
 src/atempo.rs                        |  47 +++++--
 src/bin/omniplay/commands/play.rs    |   2 +-
 src/bin/omniplay/commands/yt_play.rs |   2 +-
 src/browse.rs                        |  64 ++++++++-
 src/browse_youtube.rs                |  66 +++++++++-
 src/browse_youtube_watch.rs          |  35 ++++-
 src/engine.rs                        | 274 +++++++++++++++++++++++++++++++++++++-
 src/lib.rs                           |   1 +
 src/media.rs                         |  15 +++
 src/player_bar.rs                    |  13 +-
 src/player_keys.rs                   | 307 ++++++++++++++++++++++++++++++++++++++++++
 ...
19 files changed, 1309 insertions(+), 129 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `43a75e94`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1820 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-896.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=32.03`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #896 (Y-HOTKEYS) as 6d83fac3; pushed main` |
