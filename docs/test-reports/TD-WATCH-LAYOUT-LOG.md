# 測試報告：TD-WATCH-LAYOUT-LOG

- **Issue／PR：** issue #1003，PR #1005（head `ff60d894`）
- **Review：** PASS（PR #1005，head `ff60d894`）
- **合併 commit：** `67202910`（`tools/issue.py merge 1005`）
- **日期：** 2026-12-26

## 改動檔案

```
 src/browse_youtube_watch.rs | 182 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++----
1 file changed, 173 insertions(+), 9 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `ff60d894`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2028 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1005.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1005 (TD-WATCH-LAYOUT-LOG) as 67202910; pushed main` |
