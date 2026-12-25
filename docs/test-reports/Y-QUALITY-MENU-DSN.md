# 測試報告：Y-QUALITY-MENU-DSN

- **Issue／PR：** issue #782，PR #836（head `15274a59`）
- **Review：** PASS（PR #836，head `15274a59`）
- **合併 commit：** `84426f65`（`tools/issue.py merge 836`）
- **日期：** 2026-12-25

## 改動檔案

```
 docs/design/Y-QUALITY-MENU.md |  43 +++++++++++++++++++++++++
 src/player_bar.rs             |  28 ++++++++++++++---
 src/player_menu.rs            | 105 ++++++++++++++++++++++++++++++++++++++++++++++++++++----------
 src/theme.rs                  |   2 ++
 src/ui.rs                     |   9 +++++-
5 files changed, 165 insertions(+), 22 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `15274a59`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1761 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-836.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=7.03`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #836 (Y-QUALITY-MENU-DSN) as 84426f65; pushed main` |
