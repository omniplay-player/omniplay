# 測試報告：TD-MENU-CLOSE-ON-RESIZE

- **Issue／PR：** issue #1027，PR #1029（head `467330fb`）
- **Review：** PASS（PR #1029，head `467330fb`）
- **合併 commit：** `bb178868`（`tools/issue.py merge 1029`）
- **日期：** 2026-12-27

## 改動檔案

```
 src/context_menu.rs | 70 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++------------
1 file changed, 58 insertions(+), 12 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `467330fb`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2085 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1029.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1029 (TD-MENU-CLOSE-ON-RESIZE) as bb178868; pushed main` |
