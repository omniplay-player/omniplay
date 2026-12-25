# 測試報告：TD-CI-REGRESS-INDEX-JOB

- **Issue／PR：** issue #654，PR #660（head `d4492a85`）
- **Review：** PASS（PR #660，head `d4492a85`）
- **合併 commit：** `7a736333`（`tools/issue.py merge 660`）
- **日期：** 2026-12-24

## 改動檔案

```
 .github/workflows/build.yml | 46 +++++++++++++++++++++++++++++++++++++++++++++-
 tools/regress-index.base    |  6 ++++++
 tools/regress.sh            | 48 ++++++++++++++++++++++++++++++------------------
3 files changed, 81 insertions(+), 19 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `d4492a85`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1406 passed，4 ignored，0 failed。`omniplay` 執行檔 31 passed。log `docs/test-reports/.merge-PR-660.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #660 (TD-CI-REGRESS-INDEX-JOB) as 7a736333; pushed main` |
