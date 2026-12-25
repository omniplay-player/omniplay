# 測試報告：DEF-RELEASE-GH-R

- **Issue／PR：** issue #772，PR #773（head `d9f99307`）
- **Review：** PASS（PR #773，head `d9f99307`）
- **合併 commit：** `9c8bdc96`（`tools/issue.py merge 773`）
- **日期：** 2026-12-25

## 改動檔案

```
 docs/workflow/release.md |  4 ++--
 tools/release.py         | 30 ++++++++++++++++++++++++++++--
 tools/test_release.py    | 67 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
3 files changed, 97 insertions(+), 4 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `d9f99307`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1642 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-773.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #773 (DEF-RELEASE-GH-R) as 9c8bdc96; pushed main` |
