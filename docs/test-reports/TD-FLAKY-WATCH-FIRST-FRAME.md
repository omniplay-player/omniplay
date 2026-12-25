# 測試報告：TD-FLAKY-WATCH-FIRST-FRAME

- **Issue／PR：** issue #921，PR #923（head `46084985`）
- **Review：** PASS（PR #923，head `46084985`）
- **合併 commit：** `ee1fe915`（`tools/issue.py merge 923`）
- **日期：** 2026-12-26

## 改動檔案

```
 src/browse_youtube_watch.rs | 7 +++++++
1 file changed, 7 insertions(+)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `46084985`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1859 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-923.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #923 (TD-FLAKY-WATCH-FIRST-FRAME) as ee1fe915; pushed main` |
