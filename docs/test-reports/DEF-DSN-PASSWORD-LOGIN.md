# 測試報告：DEF-DSN-PASSWORD-LOGIN

- **Issue／PR：** issue #602，PR #606（head `5b562d16`）
- **Review：** PASS（PR #606，head `5b562d16`）
- **合併 commit：** `f3040676`（`tools/issue.py merge 606`）
- **日期：** 2026-12-24

## 改動檔案

```
 Cargo.lock                         |  117 ++++++-
 Cargo.toml                         |    1 +
 docs/usage.md                      |   59 ++--
 src/bin/omniplay/commands/login.rs |   18 +-
 src/bin/omniplay/commands/mod.rs   |    2 +-
 src/browse_relogin.rs              |   26 +-
 src/disney_auth.rs                 |  467 +++++--------------------
 src/disney_login_browser.rs        | 1058 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++
 src/lib.rs                         |    1 +
9 files changed, 1320 insertions(+), 429 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `5b562d16`） | linux SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1387 passed，4 ignored，0 failed。`omniplay` 執行檔 31 passed。log `docs/test-reports/.merge-PR-606.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #606 (DEF-DSN-PASSWORD-LOGIN) as f3040676; pushed main` |
