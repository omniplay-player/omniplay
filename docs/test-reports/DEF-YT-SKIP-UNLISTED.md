# 測試報告：DEF-YT-SKIP-UNLISTED

- **Issue／PR：** issue #1000，PR #1001（head `a25eb689`）
- **Review：** PASS（PR #1001，head `a25eb689`）
- **合併 commit：** `5f048318`（`tools/issue.py merge 1001`）
- **日期：** 2026-12-26

## 改動檔案

```
 docs/formal/ads-current.cfg.txt |  4 +++-
 docs/formal/ads.cfg             |  4 +++-
 docs/formal/ads.md              | 41 +++++++++++++++++++++++++----------------
 docs/formal/ads.tla             | 26 ++++++++++++++++++++------
 src/youtube_media.rs            | 59 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++---
5 files changed, 107 insertions(+), 27 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `a25eb689`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2013 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1001.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=17.26`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #1001 (DEF-YT-SKIP-UNLISTED) as 5f048318; pushed main` |
