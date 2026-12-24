# 測試報告：DEF-VERSION-SOURCE

- **Issue／PR：** issue #691，PR #695（head `aa51fc21`）
- **Review：** PASS（PR #695，head `aa51fc21`）
- **合併 commit：** `75693495`（`tools/issue.py merge 695`）
- **日期：** 2026-12-24

## 改動檔案

```
 Cargo.lock               |  2 +-
 Cargo.toml               |  2 +-
 docs/workflow/release.md |  4 +++-
 src/update.rs            |  5 ++++-
 tools/release.py         | 41 +++++++++++++++++++++++++++++++++++++++++
 tools/test_release.py    | 47 ++++++++++++++++++++++++++++++++++++++++++++++-
6 files changed, 96 insertions(+), 5 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `aa51fc21`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1425 passed，4 ignored，0 failed。`omniplay` 執行檔 31 passed。log `docs/test-reports/.merge-PR-695.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #695 (DEF-VERSION-SOURCE) as 75693495; pushed main` |
