# 測試報告：DEF-YT-STATS-EXIT

- **Issue／PR：** issue #983，PR #984（head `004bdcbb`）
- **Review：** PASS（PR #984，head `004bdcbb`）
- **合併 commit：** `d22f28a3`（`tools/issue.py merge 984`）
- **日期：** 2026-12-26

## 改動檔案

```
 src/bin/omniplay/commands/browse.rs |  12 ++--
 src/youtube_open.rs                 | 116 ++++++++++++++++++++++---------
 src/youtube_play.rs                 | 211 ++++++++++++++++++++++++++++++++++++++++++++++++++++----
3 files changed, 286 insertions(+), 53 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `004bdcbb`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1978 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-984.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=14.10`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #984 (DEF-YT-STATS-EXIT) as d22f28a3; pushed main` |
