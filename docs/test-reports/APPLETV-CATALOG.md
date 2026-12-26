# 測試報告：APPLETV-CATALOG

- **Issue／PR：** issue #1043，PR #1099（head `dcf5905b`）
- **Review：** PASS（PR #1099，head `dcf5905b`）
- **合併 commit：** `aa6524a4`（`tools/issue.py merge 1099`）
- **日期：** 2026-12-27

## 改動檔案

```
 docs/usage.md                       |   8 ++
 src/appletv_auth.rs                 |   2 +-
 src/appletv_catalog.rs              | 338 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++
 src/appletv_catalog/tests.rs        | 318 ++++++++++++++++++++++++++++++++++++++++++++++++++++
 src/appletv_play.rs                 | 168 +---------------------------
 src/appletv_play/tests.rs           |   3 +-
 src/appletv_web.rs                  | 179 ++++++++++++++++++++++++++++++
 src/bin/omniplay/commands/browse.rs |  18 ++-
 src/bin/omniplay/commands/play.rs   |   3 +-
 src/browse.rs                       |  70 +++++++++++-
 src/browse_accounts.rs              |  37 ++++++-
 src/browse_relogin.rs               |  19 +++-
 src/cdm.rs                          |   7 +-
 src/lib.rs                          |   2 +
 ...
17 files changed, 1011 insertions(+), 188 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `dcf5905b`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2233 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1099.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1099 (APPLETV-CATALOG) as aa6524a4; pushed main` |
