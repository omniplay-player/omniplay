# 測試報告：UX-SKIP-WEB-RULES

- **Issue／PR：** issue #680，PR #683（head `a9e2ea2d`）
- **Review：** PASS（PR #683，head `a9e2ea2d`）
- **合併 commit：** `dfb89ce2`（`tools/issue.py merge 683`）
- **日期：** 2026-12-25

## 改動檔案

```
 docs/design/UX-SKIP-WEB-RULES.md |  45 ++++++++
 docs/usage.md                    |   8 +-
 src/player_bar.rs                |   5 +
 src/player_skip.rs               | 368 ++++++++++++++++++++++++++++++++++++++++-------------------
 src/ui.rs                        |   5 +-
5 files changed, 310 insertions(+), 121 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `a9e2ea2d`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1541 passed，4 ignored，0 failed。log `docs/test-reports/.merge-PR-683.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #683 (UX-SKIP-WEB-RULES) as dfb89ce2; pushed main` |
