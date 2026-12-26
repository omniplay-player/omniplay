# 測試報告：Y-RESUME-POS

- **Issue／PR：** issue #1010，PR #1014（head `33a3b064`）
- **Review：** PASS（PR #1014，head `33a3b064`）
- **合併 commit：** `7a425a03`（`tools/issue.py merge 1014`）
- **日期：** 2026-12-26

## 改動檔案

```
 src/browse.rs               | 314 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++-------
 src/browse_youtube.rs       | 119 +++++++++++++++++++-----
 src/browse_youtube_watch.rs |  57 ++++++------
 src/lib.rs                  |   1 +
 src/youtube_catalog.rs      |  57 ++++++++++--
 src/youtube_resume.rs       | 185 ++++++++++++++++++++++++++++++++++++++
6 files changed, 642 insertions(+), 91 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `33a3b064`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2060 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1014.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=11.99`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #1014 (Y-RESUME-POS) as 7a425a03; pushed main` |
