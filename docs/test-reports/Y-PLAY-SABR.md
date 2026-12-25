# 測試報告：Y-PLAY-SABR

- **Issue／PR：** issue #703，PR #707（head `43ed153e`）
- **Review：** PASS（PR #707，head `43ed153e`）
- **合併 commit：** `50b89ecc`（`tools/issue.py merge 707`）
- **日期：** 2026-12-25

## 改動檔案

```
 src/engine.rs        |  188 ++++++++++-
 src/lib.rs           |    1 +
 src/nfsource.rs      |   70 +++++
 src/youtube_media.rs | 1203 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
4 files changed, 1454 insertions(+), 8 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `43ed153e`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1563 passed，5 ignored，0 failed。log `docs/test-reports/.merge-PR-707.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=24.09`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #707 (Y-PLAY-SABR) as 50b89ecc; pushed main` |
