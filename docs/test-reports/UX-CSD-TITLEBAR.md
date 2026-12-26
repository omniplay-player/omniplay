# 測試報告：UX-CSD-TITLEBAR

- **Issue／PR：** issue #898，PR #900（head `6f335c8d`）
- **Review：** PASS（PR #900，head `6f335c8d`）
- **合併 commit：** `c9fe19db`（`tools/issue.py merge 900`）
- **日期：** 2026-12-26

## 改動檔案

```
 docs/design/UX-CSD-TITLEBAR.md             | 121 ++++++++++++++++
 docs/design/UX-CSD-TITLEBAR/focus.png      | Bin 0 -> 812661 bytes
 docs/design/UX-CSD-TITLEBAR/fullscreen.png | Bin 0 -> 1757137 bytes
 docs/design/UX-CSD-TITLEBAR/maximized.png  | Bin 0 -> 1673027 bytes
 docs/design/UX-CSD-TITLEBAR/window.png     | Bin 0 -> 698183 bytes
 docs/usage.md                              |  24 +++-
 src/app_window.rs                          | 380 ++++++++++++++++++++++++++++++++++++++++++++++++-
 src/browse.rs                              | 260 ++++++++++++++++++++++++++++++++-
 src/browse_home.rs                         |  61 ++++++--
 src/browse_nav.rs                          |  13 ++
 src/platform/windows.rs                    | 107 ++++++++++++++
 src/theme.rs                               |   8 ++
12 files changed, 956 insertions(+), 18 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `6f335c8d`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1854 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-900.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #900 (UX-CSD-TITLEBAR) as c9fe19db; pushed main` |
