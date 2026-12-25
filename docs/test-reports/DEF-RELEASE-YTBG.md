# 測試報告：DEF-RELEASE-YTBG

- **Issue／PR：** issue #783，PR #785（head `c94c1b9e`）
- **Review：** PASS（PR #785，head `c94c1b9e`）
- **合併 commit：** `51dacab4`（`tools/issue.py merge 785`）
- **日期：** 2026-12-25

## 改動檔案

```
 .github/workflows/build.yml | 25 ++++++++++++++++++-------
 assets/linux/README.txt     |  5 +++--
 assets/linux/install.sh     |  8 +++++++-
3 files changed, 28 insertions(+), 10 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `c94c1b9e`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1649 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-785.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #785 (DEF-RELEASE-YTBG) as 51dacab4; pushed main` |
