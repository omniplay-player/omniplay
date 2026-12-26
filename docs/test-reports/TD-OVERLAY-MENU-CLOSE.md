# 測試報告：TD-OVERLAY-MENU-CLOSE

- **Issue／PR：** issue #1015，PR #1017（head `d2b99147`）
- **Review：** PASS（PR #1017，head `d2b99147`）
- **合併 commit：** `8b7baeb8`（`tools/issue.py merge 1017`）
- **日期：** 2026-12-27

## 改動檔案

```
 docs/design/Y-OVERLAY-PLAY.md |   2 +-
 src/ui.rs                     | 196 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
2 files changed, 197 insertions(+), 1 deletion(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `d2b99147`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2064 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1017.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=4.14`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #1017 (TD-OVERLAY-MENU-CLOSE) as 8b7baeb8; pushed main` |
