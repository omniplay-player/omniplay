# 測試報告：DEF-ATV-PLAYLIST-KID

- **Issue／PR：** issue #1114，PR #1115（head `aec0fbfe`）
- **Review：** PASS（PR #1115，head `aec0fbfe`）
- **合併 commit：** `9a1b2942`（`tools/issue.py merge 1115`）
- **日期：** 2026-12-27

## 改動檔案

```
 src/engine.rs | 438 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++--------
1 file changed, 396 insertions(+), 42 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `aec0fbfe`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2268 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1115.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=10.04`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #1115 (DEF-ATV-PLAYLIST-KID) as 9a1b2942; pushed main` |
