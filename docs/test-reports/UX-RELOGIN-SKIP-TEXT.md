# 測試報告：UX-RELOGIN-SKIP-TEXT

- **Issue／PR：** issue #1117，PR #1121（head `66a71573`）
- **Review：** PASS（PR #1121，head `66a71573`）
- **合併 commit：** `fd786ffd`（`tools/issue.py merge 1121`）
- **日期：** 2026-12-27

## 改動檔案

```
 src/browse_relogin.rs | 64 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++--
1 file changed, 62 insertions(+), 2 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `66a71573`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2271 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1121.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1121 (UX-RELOGIN-SKIP-TEXT) as fd786ffd; pushed main` |
