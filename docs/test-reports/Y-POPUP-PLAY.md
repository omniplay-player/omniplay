# 測試報告：Y-POPUP-PLAY

- **Issue／PR：** issue #976，PR #985（head `3da7f075`）
- **Review：** PASS（PR #985，head `3da7f075`）
- **合併 commit：** `c1ffc68c`（`tools/issue.py merge 985`）
- **日期：** 2026-12-26

## 改動檔案

```
 docs/usage.md         |   28 +-
 src/app_window.rs     |   17 +
 src/browse.rs         | 1227 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++----------
 src/browse_youtube.rs |  110 ++++++-
 src/ui.rs             |   70 ++--
 src/window_state.rs   |   57 +++-
6 files changed, 1295 insertions(+), 214 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `3da7f075`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1995 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-985.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=5.41`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #985 (Y-POPUP-PLAY) as c1ffc68c; pushed main` |
