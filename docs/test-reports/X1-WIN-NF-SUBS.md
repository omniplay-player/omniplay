# 測試報告：X1-WIN-NF-SUBS

- **Issue／PR：** issue #747，PR #754（head `5dcb76fc`）
- **Review：** PASS（PR #754，head `5dcb76fc`）
- **合併 commit：** `ef0721cd`（`tools/issue.py merge 754`）
- **日期：** 2026-12-26

## 改動檔案

```
 src/msl.rs | 4 ++--
1 file changed, 2 insertions(+), 2 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `5dcb76fc`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1762 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-754.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #754 (X1-WIN-NF-SUBS) as ef0721cd; pushed main` |
