# 測試報告：Y-ADS-REQ

- **Issue／PR：** issue #829，PR #831（head `a9e9f6ec`）
- **Review：** PASS（PR #831，head `a9e9f6ec`）
- **合併 commit：** `856b8809`（`tools/issue.py merge 831`）
- **日期：** 2026-12-25

## 改動檔案

```
 src/youtube_media.rs | 133 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++-----
1 file changed, 125 insertions(+), 8 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `a9e9f6ec`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1691 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-831.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=3.63`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #831 (Y-ADS-REQ) as 856b8809; pushed main` |
