# 測試報告：UX-MERGED-LIST

- **Issue／PR：** issue #615，PR #684（head `0e31c9ed`）
- **Review：** PASS（PR #684，head `0e31c9ed`）
- **合併 commit：** `81cd26e9`（`tools/issue.py merge 684`）
- **日期：** 2026-12-25

## 改動檔案

```
 docs/design/UX-MERGED-LIST.md            | 109 +++++++++++++
 docs/usage.md                            |  19 ++-
 src/browse.rs                            | 453 ++++++++++++++++++++++++++++++++++++++++++++++++---
 src/browse_home.rs                       |  88 +++++++++-
 src/browse_nav.rs                        |   5 +-
 src/browse_switch.rs                     |  29 ++--
 src/merge.rs                             |  89 ++++++++++
 tests/fixtures/browse/disney-titles.json | 102 ++++++++++++
 tests/fixtures/browse/gen-disney.py      |   7 +-
9 files changed, 858 insertions(+), 43 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `0e31c9ed`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1444 passed，4 ignored，0 failed。log `docs/test-reports/.merge-PR-684.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #684 (UX-MERGED-LIST) as 81cd26e9; pushed main` |
