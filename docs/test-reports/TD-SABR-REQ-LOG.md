# 測試報告：TD-SABR-REQ-LOG

- **Issue／PR：** issue #928，PR #929（head `c7eca431`）
- **Review：** PASS（PR #929，head `c7eca431`）
- **合併 commit：** `7f58f917`（`tools/issue.py merge 929`）
- **日期：** 2026-12-26

## 改動檔案

```
 src/youtube_media.rs | 57 ++++++++++++++++++++++++++++++++++++++++++++++++++++++---
 src/youtube_sabr.rs  | 72 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++-
2 files changed, 125 insertions(+), 4 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `c7eca431`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1874 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-929.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=9.64`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #929 (TD-SABR-REQ-LOG) as 7f58f917; pushed main` |
