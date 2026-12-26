# 測試報告：TD-LOGIN-LASTOK

- **Issue／PR：** issue #835，PR #845（head `a9cea8c3`）
- **Review：** PASS（PR #845，head `a9cea8c3`）
- **合併 commit：** `1c9165d1`（`tools/issue.py merge 845`）
- **日期：** 2026-12-25

## 改動檔案

```
 src/bin/omniplay/commands/browse.rs |   2 +
 src/bin/omniplay/commands/login.rs  |   2 +
 src/browse_accounts.rs              |  36 +++++++++--
 src/disney_catalog.rs               |  25 ++++++-
 src/lib.rs                          |   1 +
 src/login_lastok.rs                 | 198 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++
6 files changed, 259 insertions(+), 5 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `a9cea8c3`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1739 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-845.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #845 (TD-LOGIN-LASTOK) as 1c9165d1; pushed main` |
