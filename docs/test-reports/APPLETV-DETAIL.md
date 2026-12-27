# 測試報告：APPLETV-DETAIL

- **Issue／PR：** issue #1044，PR #1110（head `20a560d9`）
- **Review：** PASS（PR #1110，head `20a560d9`）
- **合併 commit：** `fad28d76`（`tools/issue.py merge 1110`）
- **日期：** 2026-12-27

## 改動檔案

```
 docs/usage.md                       |   5 +-
 src/appletv_catalog.rs              | 433 ++++++++++++++++++++++++++++++++++++++++++++++----------
 src/appletv_catalog/tests.rs        | 219 +++++++++++++++++++++++++++-
 src/appletv_login.rs                |  24 +++-
 src/appletv_play.rs                 |  71 +++++++---
 src/appletv_play/tests.rs           |  21 +++
 src/appletv_web.rs                  |   2 +
 src/bin/omniplay/commands/browse.rs |  18 ++-
 src/browse.rs                       | 101 +++++++++++--
9 files changed, 777 insertions(+), 117 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `20a560d9`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2246 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1110.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1110 (APPLETV-DETAIL) as fad28d76; pushed main` |
