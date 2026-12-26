# 測試報告：Y-ADS-AD-FORMAT

- **Issue／PR：** issue #936，PR #937（head `1cfd097a`）
- **Review：** PASS（PR #937，head `1cfd097a`）
- **合併 commit：** `d94d6eb6`（`tools/issue.py merge 937`）
- **日期：** 2026-12-26

## 改動檔案

```
 src/youtube_ads.rs   | 98 ++++++++++++++++++++++++++++++++++++++++++++++--------------------------
 src/youtube_media.rs | 81 ++++++++++++++++++++++++++++++++---------------------------
 src/youtube_play.rs  | 64 +++++++++++++++++++++++++++++++++++++----------
3 files changed, 159 insertions(+), 84 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `1cfd097a`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1895 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-937.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=29.96`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #937 (Y-ADS-AD-FORMAT) as d94d6eb6; pushed main` |
