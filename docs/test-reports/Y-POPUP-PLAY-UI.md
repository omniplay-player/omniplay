# 測試報告：Y-POPUP-PLAY-UI

- **Issue／PR：** issue #995，PR #997（head `5911caf3`）
- **Review：** PASS（PR #997，head `5911caf3`）
- **合併 commit：** `2bf018a4`（`tools/issue.py merge 997`）
- **日期：** 2026-12-26

## 改動檔案

```
 docs/design/Y-POPUP-PLAY.md              | 119 +++++++++++++++++++++++
 docs/design/Y-POPUP-PLAY/maximized.png   | Bin 0 -> 1324343 bytes
 docs/design/Y-POPUP-PLAY/no-chapters.png | Bin 0 -> 638306 bytes
 docs/design/Y-POPUP-PLAY/window.png      | Bin 0 -> 692508 bytes
 docs/usage.md                            |   2 +-
 src/browse.rs                            |  28 ++++++
 src/browse_youtube.rs                    |  26 ++++++
 src/player_bar.rs                        | 158 +++++++++++++++++++++++++++----
 src/ui.rs                                | 259 ++++++++++++++++++++++++++++++++++++++++++++++++---
9 files changed, 558 insertions(+), 34 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `5911caf3`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2012 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-997.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=6.87`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #997 (Y-POPUP-PLAY-UI) as 2bf018a4; pushed main` |
