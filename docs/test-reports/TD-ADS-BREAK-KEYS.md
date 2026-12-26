# 測試報告：TD-ADS-BREAK-KEYS

- **Issue／PR：** issue #934，PR #935（head `70224234`）
- **Review：** PASS（PR #935，head `70224234`）
- **合併 commit：** `cb3ccfb5`（`tools/issue.py merge 935`）
- **日期：** 2026-12-26

## 改動檔案

```
 src/youtube_ads.rs  | 175 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++---------
 src/youtube_play.rs | 100 ++++++++++++++++++++++++++++++++++++++---
2 files changed, 248 insertions(+), 27 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `70224234`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1894 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-935.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=9.04`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #935 (TD-ADS-BREAK-KEYS) as cb3ccfb5; pushed main` |
