# 測試報告：TD-YT-PLAY-DEAD

- **Issue／PR：** issue #850，PR #872（head `b2be7e02`）
- **Review：** PASS（PR #872，head `b2be7e02`）
- **合併 commit：** `869179a6`（`tools/issue.py merge 872`）
- **日期：** 2026-12-26

## 改動檔案

```
 src/browse.rs         |  3 +++
 src/browse_youtube.rs | 16 ++++++------
 src/youtube_login.rs  | 30 +++++++++++++++++++++++
 src/youtube_open.rs   | 12 +++++++++
 src/youtube_play.rs   | 94 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++---
5 files changed, 144 insertions(+), 11 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `b2be7e02`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1770 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-872.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=34.47`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #872 (TD-YT-PLAY-DEAD) as 869179a6; pushed main` |
