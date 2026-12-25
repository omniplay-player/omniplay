# 測試報告：TD-FLAKY-YPLAY-TMP

- **Issue／PR：** issue #924，PR #926（head `a27a6894`）
- **Review：** PASS（PR #926，head `a27a6894`）
- **合併 commit：** `836ae19b`（`tools/issue.py merge 926`）
- **日期：** 2026-12-26

## 改動檔案

```
 src/youtube_play.rs | 14 +++++++++++++-
1 file changed, 13 insertions(+), 1 deletion(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `a27a6894`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1860 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-926.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #926 (TD-FLAKY-YPLAY-TMP) as 836ae19b; pushed main` |
