# 測試報告：DEF-RELEASE-ARCH

- **Issue／PR：** issue #811，PR #812（head `e5bc8722`）
- **Review：** PASS（PR #812，head `e5bc8722`）
- **合併 commit：** `ab76983b`（`tools/issue.py merge 812`）
- **日期：** 2026-12-25

## 改動檔案

```
 .github/workflows/build.yml | 64 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++-----
 assets/linux/README.txt     | 11 +++++++----
 docs/workflow/release.md    | 26 +++++++++++++++++++-------
 tools/release.py            | 25 ++++++++++++++-----------
 tools/test_release.py       | 24 +++++++++++++-----------
5 files changed, 112 insertions(+), 38 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `e5bc8722`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1666 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-812.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #812 (DEF-RELEASE-ARCH) as ab76983b; pushed main` |
