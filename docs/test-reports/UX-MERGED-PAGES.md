# 測試報告：UX-MERGED-PAGES

- **Issue／PR：** issue #616，PR #667（head `87d1244a`）
- **Review：** PASS（PR #667，head `87d1244a`）
- **合併 commit：** `0b204379`（`tools/issue.py merge 667`）
- **日期：** 2026-12-25

## 改動檔案

```
 docs/design/UX-MERGED-PAGES.md |  61 +++++++++++
 docs/usage.md                  |  13 ++-
 src/browse.rs                  | 125 ++++++++++++++++++-----
 src/browse_feed.rs             |   8 +-
 src/browse_grid.rs             | 336 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++-
 src/browse_home.rs             |   2 +-
 src/browse_nav.rs              |   2 +
 src/browse_switch.rs           |  91 ++++++++++++++++-
8 files changed, 600 insertions(+), 38 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `87d1244a`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1539 passed，4 ignored，0 failed。log `docs/test-reports/.merge-PR-667.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #667 (UX-MERGED-PAGES) as 0b204379; pushed main` |
