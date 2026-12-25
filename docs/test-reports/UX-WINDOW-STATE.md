# 測試報告：UX-WINDOW-STATE

- **Issue／PR：** issue #688，PR #712（head `7769986a`）
- **Review：** PASS（PR #712，head `7769986a`）
- **合併 commit：** `6e3785a3`（`tools/issue.py merge 712`）
- **日期：** 2026-12-25

## 改動檔案

```
 docs/usage.md                                 |  22 ++
 src/app_window.rs                             |  26 +-
 src/bin/omniplay/commands/test_subs_render.rs |   2 +-
 src/bin/omniplay/commands/test_video.rs       |   2 +-
 src/browse.rs                                 |  25 +-
 src/lib.rs                                    |   1 +
 src/platform/windows.rs                       |  29 ++
 src/platform/windows/mfplay.rs                |   1 +
 src/settings.rs                               |   9 +
 src/ui.rs                                     |   4 +-
 src/window_state.rs                           | 966 ++++++++++++++++++++++++++++++++++++++++++++++
11 files changed, 1077 insertions(+), 10 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `7769986a`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1467 passed，4 ignored，0 failed。log `docs/test-reports/.merge-PR-712.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #712 (UX-WINDOW-STATE) as 6e3785a3; pushed main` |
