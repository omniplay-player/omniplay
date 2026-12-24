# 測試報告：TD-RELEASE-WIN-LEGACY

- **Issue／PR：** issue #647，PR #650（head `224a363a`）
- **Review：** PASS（PR #650，head `224a363a`）
- **合併 commit：** `05696e41`（`tools/issue.py merge 650`）
- **日期：** 2026-12-24

## 改動檔案

```
 tools/release.py      | 36 +++++++++++++++++++++++++++++++++++-
 tools/test_release.py | 27 ++++++++++++++++++++++++++-
2 files changed, 61 insertions(+), 2 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `224a363a`） | linux SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1365 passed，4 ignored，0 failed。`omniplay` 執行檔 31 passed。log `docs/test-reports/.merge-PR-650.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #650 (TD-RELEASE-WIN-LEGACY) as 05696e41; pushed main` |
