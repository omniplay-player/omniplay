# 測試報告：X1-WIN-LOGIN

- **Issue／PR：** issue #744，PR #748（head `c1b2633f`）
- **Review：** PASS（PR #748，head `c1b2633f`）
- **合併 commit：** `5f9a5d13`（`tools/issue.py merge 748`）
- **日期：** 2026-12-25

## 改動檔案

```
 docs/platforms/windows/install.md   | 16 +++++++++++++---
 docs/usage.md                       |  5 +++--
 src/bin/omniplay/commands/browse.rs |  4 ++--
 src/platform/windows.rs             | 12 +++++++++++-
4 files changed, 29 insertions(+), 8 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `c1b2633f`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1596 passed，6 ignored，0 failed。log `docs/test-reports/.merge-PR-748.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #748 (X1-WIN-LOGIN) as 5f9a5d13; pushed main` |
