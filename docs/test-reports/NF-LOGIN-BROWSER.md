# 測試報告：NF-LOGIN-BROWSER

- **Issue／PR：** issue #817，PR #833（head `79b4d0b4`）
- **Review：** PASS（PR #833，head `79b4d0b4`）
- **合併 commit：** `4fbeeb8d`（`tools/issue.py merge 833`）
- **日期：** 2026-12-25

## 改動檔案

```
 src/bin/omniplay/commands/browse.rs |  33 +++-
 src/bin/omniplay/commands/login.rs  |  18 +-
 src/browse.rs                       |  68 +++++--
 src/browse_relogin.rs               |  30 ++-
 src/netflix.rs                      | 598 +++++++++++++++++++++++++++++++++++++++++++++++++++++++-
5 files changed, 719 insertions(+), 28 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `79b4d0b4`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1706 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-833.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #833 (NF-LOGIN-BROWSER) as 4fbeeb8d; pushed main` |
