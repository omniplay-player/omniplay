# 測試報告：TD-POPUP-WINDOW-FAIL

- **Issue／PR：** issue #989，PR #996（head `4ea006f6`）
- **Review：** PASS（PR #996，head `4ea006f6`）
- **合併 commit：** `4bbe150c`（`tools/issue.py merge 996`）
- **日期：** 2026-12-26

## 改動檔案

```
 src/browse.rs | 102 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++----
1 file changed, 98 insertions(+), 4 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `4ea006f6`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2004 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-996.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=4.85`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #996 (TD-POPUP-WINDOW-FAIL) as 4bbe150c; pushed main` |
