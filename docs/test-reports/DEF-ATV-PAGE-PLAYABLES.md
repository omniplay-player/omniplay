# 測試報告：DEF-ATV-PAGE-PLAYABLES

- **Issue／PR：** issue #1124，PR #1126（head `b0ec1298`）
- **Review：** PASS（PR #1126，head `b0ec1298`）
- **合併 commit：** `e32c0879`（`tools/issue.py merge 1126`）
- **日期：** 2026-12-27

## 改動檔案

```
 src/appletv_play.rs       | 31 +++++++++++++++++++++++++++----
 src/appletv_play/tests.rs | 36 ++++++++++++++++++++++++++++++++++++
2 files changed, 63 insertions(+), 4 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `b0ec1298`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2275 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1126.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=6.00`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #1126 (DEF-ATV-PAGE-PLAYABLES) as e32c0879; pushed main` |
