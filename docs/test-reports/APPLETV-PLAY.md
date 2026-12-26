# 測試報告：APPLETV-PLAY

- **Issue／PR：** issue #1036，PR #1058（head `32dc286c`）
- **Review：** PASS（PR #1058，head `32dc286c`）
- **合併 commit：** `e480e0ba`（`tools/issue.py merge 1058`）
- **日期：** 2026-12-27

## 改動檔案

```
 docs/usage.md                     |  26 ++
 src/appletv_play.rs               | 790 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
 src/appletv_play/tests.rs         | 601 ++++++++++++++++++++++++++++++++++++++++++++
 src/bin/omniplay/commands/play.rs |  87 ++++++-
 src/engine.rs                     |  12 +-
 src/hls.rs                        |  75 +++++-
 src/hls/tests.rs                  |  20 ++
 src/nfsource.rs                   |   5 +
 src/playguard.rs                  |  12 +-
 tools/hooks/display_guard.py      |  24 +-
 tools/hooks/test_display_guard.py |  21 ++
11 files changed, 1645 insertions(+), 28 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `32dc286c`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2158 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1058.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=55.17`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #1058 (APPLETV-PLAY) as e480e0ba; pushed main` |
