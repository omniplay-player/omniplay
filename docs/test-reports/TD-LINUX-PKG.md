# 測試報告：TD-LINUX-PKG

- **Issue／PR：** issue #645，PR #648（head `c22de49e`）
- **Review：** PASS（PR #648，head `c22de49e`）
- **合併 commit：** `bf2304b5`（`tools/issue.py merge 648`）
- **日期：** 2026-12-25

## 改動檔案

```
 .github/workflows/build.yml |  26 ++-
 assets/linux/README.txt     |  27 +++
 docs/usage.md               |  28 +--
 docs/workflow/release.md    | 168 ++++------------
 tools/release.py            | 702 +++++++++++++---------------------------------------------------
 tools/test_release.py       | 670 ++++++++++++++-----------------------------------------------
6 files changed, 376 insertions(+), 1245 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `c22de49e`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1602 passed，6 ignored，0 failed。log `docs/test-reports/.merge-PR-648.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #648 (TD-LINUX-PKG) as bf2304b5; pushed main` |
