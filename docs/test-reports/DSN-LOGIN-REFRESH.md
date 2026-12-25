# 測試報告：DSN-LOGIN-REFRESH

- **Issue／PR：** issue #828，PR #842（head `c5c65579`）
- **Review：** PASS（PR #842，head `c5c65579`）
- **合併 commit：** `00617be5`（`tools/issue.py merge 842`）
- **日期：** 2026-12-25

## 改動檔案

```
 src/bin/omniplay/commands/browse.rs | 104 +++++++++++++++++++++++++++++++++++++++++++++++---------
 src/browse.rs                       |   4 +--
 src/browse_relogin.rs               |   9 +++++
 src/disney_login_browser.rs         |  82 ++++++++++++++++++++++++++++++++++++++++++++
4 files changed, 180 insertions(+), 19 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `c5c65579`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1727 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-842.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #842 (DSN-LOGIN-REFRESH) as 00617be5; pushed main` |
