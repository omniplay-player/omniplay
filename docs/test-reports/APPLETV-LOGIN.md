# 測試報告：APPLETV-LOGIN

- **Issue／PR：** issue #1035，PR #1042（head `886cd49b`）
- **Review：** PASS（PR #1042，head `886cd49b`）
- **合併 commit：** `d7ce2714`（`tools/issue.py merge 1042`）
- **日期：** 2026-12-27

## 改動檔案

```
 docs/usage.md                      |  44 ++++-
 src/appletv_auth.rs                | 598 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++
 src/appletv_login.rs               | 507 ++++++++++++++++++++++++++++++++++++++++++++++++
 src/bin/omniplay/commands/login.rs |  20 +-
4 files changed, 1165 insertions(+), 4 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `886cd49b`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2131 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1042.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1042 (APPLETV-LOGIN) as d7ce2714; pushed main` |
