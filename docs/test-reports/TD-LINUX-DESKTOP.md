# 測試報告：TD-LINUX-DESKTOP

- **Issue／PR：** issue #752，PR #763（head `a255a96a`）
- **Review：** PASS（PR #763，head `a255a96a`）
- **合併 commit：** `9319df1a`（`tools/issue.py merge 763`）
- **日期：** 2026-12-25

## 改動檔案

```
 .github/workflows/build.yml | 31 ++++++++++++++++++++++++++++---
 assets/linux/install.sh     | 48 ++++++++++++++++++++++++++++++++++++++++++++++++
 docs/usage.md               | 10 ++++++++--
3 files changed, 84 insertions(+), 5 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `a255a96a`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1617 passed，7 ignored，0 failed。log `docs/test-reports/.merge-PR-763.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #763 (TD-LINUX-DESKTOP) as 9319df1a; pushed main` |
