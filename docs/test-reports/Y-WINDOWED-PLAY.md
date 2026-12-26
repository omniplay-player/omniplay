# 測試報告：Y-WINDOWED-PLAY

- **Issue／PR：** issue #889，PR #895（head `0d69304e`）
- **Review：** PASS（PR #895，head `0d69304e`）
- **合併 commit：** `88d9d587`（`tools/issue.py merge 895`）
- **日期：** 2026-12-26

## 改動檔案

```
 docs/design/Y-WINDOWED-PLAY.md             |  90 ++++++++++++++
 docs/design/Y-WINDOWED-PLAY/fullscreen.png | Bin 0 -> 187394 bytes
 docs/design/Y-WINDOWED-PLAY/window.png     | Bin 0 -> 164066 bytes
 docs/usage.md                              |  12 +-
 src/bin/omniplay/commands/browse.rs        |   2 +
 src/browse.rs                              |  46 +++++++-
 src/player_bar.rs                          |  19 ++-
 src/player_menu.rs                         |   5 +-
 src/ui.rs                                  | 309 ++++++++++++++++++++++++++++++++++++++++++++++++-
 src/window_state.rs                        | 218 ++++++++++++++++++++++++++++++++--
10 files changed, 680 insertions(+), 21 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `0d69304e`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1796 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-895.log` |
| regress | regress 有 1 項差異：`play.dropped_pct` 0.42→0.98（規則 ≤ base+0.5）。`load_max=48.35`。反過來順序重跑 2 次（new 4.03 %、base 0.00 %，負載不同）無法判定。lead 判定是負載雜訊：#895 在 `ui.rs` 只改按鍵處理（windowed 旗標、Backspace、Esc），每格的繪製路徑沒有改，test-play（Sintel）不呼叫 `set_windowed`（決定 79） |
| 合併與 push | `MERGED PR #895 (Y-WINDOWED-PLAY) as 88d9d587; pushed main` |
