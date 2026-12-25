# 測試報告：Y-LOGIN

- **Issue／PR：** issue #698，PR #705（head `6a4b2b07`）
- **Review：** PASS（PR #705，head `6a4b2b07`）
- **合併 commit：** `4d248c11`（`tools/issue.py merge 705`）
- **日期：** 2026-12-25

## 改動檔案

```
 docs/usage.md                      |  26 ++++++++
 src/bin/omniplay/commands/login.rs |  27 +++++++-
 src/bin/omniplay/commands/mod.rs   |   3 +-
 src/lib.rs                         |   1 +
 src/youtube_login.rs               | 205 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++
5 files changed, 258 insertions(+), 4 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `6a4b2b07`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1474 passed，4 ignored，0 failed。log `docs/test-reports/.merge-PR-705.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #705 (Y-LOGIN) as 4d248c11; pushed main` |
