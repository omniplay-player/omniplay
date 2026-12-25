# 測試報告：DEF-YT-RELOGIN

- **Issue／PR：** issue #781，PR #821（head `98387cfc`）
- **Review：** PASS（PR #821，head `98387cfc`）
- **合併 commit：** `da5633fa`（`tools/issue.py merge 821`）
- **日期：** 2026-12-25

## 改動檔案

```
 src/browse_youtube.rs  | 274 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++--
 src/youtube_catalog.rs |  33 ++++++++-
 src/youtube_login.rs   |  14 +++-
 src/youtube_play.rs    |  19 ++++-
4 files changed, 327 insertions(+), 13 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `98387cfc`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1720 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-821.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=7.61`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #821 (DEF-YT-RELOGIN) as da5633fa; pushed main` |
