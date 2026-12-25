# 測試報告：TD-YT-REQ-UNIFY

- **Issue／PR：** issue #810，PR #853（head `d3275808`）
- **Review：** PASS（PR #853，head `d3275808`）
- **合併 commit：** `4aca5b66`（`tools/issue.py merge 853`）
- **日期：** 2026-12-25

## 改動檔案

```
 src/bin/omniplay-ytbg/main.rs | 28 ++++++++++++++++++++--------
 src/youtube_bg.rs             | 37 +++++++++++++++++++++++--------------
 src/youtube_catalog.rs        | 32 ++++++++++++++++++++++++++++----
 src/youtube_play.rs           | 53 ++++++++++++++++++++++-------------------------------
4 files changed, 93 insertions(+), 57 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `d3275808`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1745 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-853.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=27.35`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #853 (TD-YT-REQ-UNIFY) as 4aca5b66; pushed main` |
