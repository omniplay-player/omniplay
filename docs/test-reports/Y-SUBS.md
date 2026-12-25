# 測試報告：Y-SUBS

- **Issue／PR：** issue #746，PR #751（head `f687b469`）
- **Review：** PASS（PR #751，head `f687b469`）
- **合併 commit：** `a73218f3`（`tools/issue.py merge 751`）
- **日期：** 2026-12-25

## 改動檔案

```
 src/lib.rs          |   1 +
 src/ui.rs           |  22 +++++++++
 src/youtube_open.rs |  22 +++++----
 src/youtube_play.rs |  14 +++++-
 src/youtube_subs.rs | 175 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
5 files changed, 224 insertions(+), 10 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `f687b469`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1617 passed，7 ignored，0 failed。log `docs/test-reports/.merge-PR-751.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #751 (Y-SUBS) as a73218f3; pushed main` |
