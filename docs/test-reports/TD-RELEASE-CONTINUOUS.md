# 測試報告：TD-RELEASE-CONTINUOUS

- **Issue／PR：** issue #727，PR #729（head `5f651e2d`）
- **Review：** PASS（PR #729，head `5f651e2d`）
- **合併 commit：** `709dbab5`（`tools/issue.py merge 729`）
- **日期：** 2026-12-25

## 改動檔案

```
 docs/workflow/release.md |  29 +++++++++++++++++
 tools/release.py         |  91 +++++++++++++++++++++++++++++++++++++++++++++++++++--
 tools/test_release.py    | 115 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
3 files changed, 232 insertions(+), 3 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `5f651e2d`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1539 passed，4 ignored，0 failed。log `docs/test-reports/.merge-PR-729.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #729 (TD-RELEASE-CONTINUOUS) as 709dbab5; pushed main` |
