# 測試報告：DEF-YT-AD-FAIL-SKIP

- **Issue／PR：** issue #954，PR #960（head `ade1111f`）
- **Review：** PASS（PR #960，head `ade1111f`）
- **合併 commit：** `ba3a41fd`（`tools/issue.py merge 960`）
- **日期：** 2026-12-26

## 改動檔案

```
 src/bin/omniplay/commands/yt_play.rs |  94 ++++++++++++-----
 src/browse.rs                        | 314 +++++++++++++++++++++++++++++++++++++++++++++++++++----
 src/ui.rs                            | 130 ++++++++++++++++++++---
3 files changed, 480 insertions(+), 58 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `ade1111f`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1924 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-960.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=7.18`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #960 (DEF-YT-AD-FAIL-SKIP) as ba3a41fd; pushed main` |
