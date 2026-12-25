# 測試報告：DEF-FLAKY-DSN-WAIT

- **Issue／PR：** issue #787，PR #795（head `2ae78496`）
- **Review：** PASS（PR #795，head `2ae78496`）
- **合併 commit：** `998b5d51`（`tools/issue.py merge 795`）
- **日期：** 2026-12-25

## 改動檔案

```
 src/disney_play.rs | 5 ++++-
1 file changed, 4 insertions(+), 1 deletion(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `2ae78496`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1649 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-795.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #795 (DEF-FLAKY-DSN-WAIT) as 998b5d51; pushed main` |
