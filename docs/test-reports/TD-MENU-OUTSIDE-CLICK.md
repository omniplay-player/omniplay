# 測試報告：TD-MENU-OUTSIDE-CLICK

- **Issue／PR：** issue #1018，PR #1020（head `901edf0d`）
- **Review：** PASS（PR #1020，head `901edf0d`）
- **合併 commit：** `ed0ba06d`（`tools/issue.py merge 1020`）
- **日期：** 2026-12-27

## 改動檔案

```
 docs/design/UX-CONTEXT-MENU-BROWSE.md |  18 +++---
 docs/design/UX-CONTEXT-MENU-PLAYER.md |   9 +--
 docs/usage.md                         |   5 +-
 src/browse.rs                         |  45 ++++++++++++-
 src/context_menu.rs                   | 187 ++++++++++++++++++++++++++++++++++++------------------
 src/ui.rs                             |   5 +-
6 files changed, 184 insertions(+), 85 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `901edf0d`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2081 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1020.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1020 (TD-MENU-OUTSIDE-CLICK) as ed0ba06d; pushed main` |
