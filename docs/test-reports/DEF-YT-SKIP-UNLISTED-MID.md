# 測試報告：DEF-YT-SKIP-UNLISTED-MID

- **Issue／PR：** issue #1002，PR #1004（head `8bb7797a`）
- **Review：** PASS（PR #1004，head `8bb7797a`）
- **合併 commit：** `bc35d8d1`（`tools/issue.py merge 1004`）
- **日期：** 2026-12-26

## 改動檔案

```
 docs/formal/ads-current.cfg.txt |  3 +-
 docs/formal/ads.cfg             |  3 +-
 docs/formal/ads.md              | 40 +++++++++++++++----------
 docs/formal/ads.tla             | 95 +++++++++++++++++++++++++++++++----------------------------
 src/youtube_media.rs            | 97 ++++++++++++++++++++++++++++++++++++++++++++++++++++---------
 src/youtube_play.rs             | 63 ++++++++++++++++++++++++++++++++++++---
6 files changed, 223 insertions(+), 78 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `8bb7797a`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2026 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1004.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=18.61`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #1004 (DEF-YT-SKIP-UNLISTED-MID) as bc35d8d1; pushed main` |
