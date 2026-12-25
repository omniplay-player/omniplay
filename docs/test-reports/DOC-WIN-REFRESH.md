# 測試報告：DOC-WIN-REFRESH

- **Issue／PR：** issue #739，PR #762（head `21c8beb7`）
- **Review：** PASS（PR #762，head `21c8beb7`）
- **合併 commit：** `7e202df9`（`tools/issue.py merge 762`）
- **日期：** 2026-12-25

## 改動檔案

```
 docs/platforms/windows/install.md | 11 +++++++----
 docs/usage.md                     |  9 +++++----
2 files changed, 12 insertions(+), 8 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `21c8beb7`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1617 passed，7 ignored，0 failed。log `docs/test-reports/.merge-PR-762.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #762 (DOC-WIN-REFRESH) as 7e202df9; pushed main` |
