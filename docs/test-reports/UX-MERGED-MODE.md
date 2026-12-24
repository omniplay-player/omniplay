# 測試報告：UX-MERGED-MODE

- **Issue／PR：** issue #613，PR #620（head `69f16017`）
- **Review：** PASS（PR #620，head `69f16017`）
- **合併 commit：** `6b7ff487`（`tools/issue.py merge 620`）
- **日期：** 2026-12-24

## 改動檔案

```
 docs/design/UX-MERGED-MODE.md |  51 ++++++++++++++
 docs/usage.md                 |  20 ++++++
 src/browse.rs                 | 135 +++++++++++++++++++++++++++++++++--
 src/browse_profile.rs         |  12 ++++
 src/browse_settings.rs        | 236 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
 src/lib.rs                    |   2 +
 src/merge.rs                  |  71 +++++++++++++++++++
 src/settings.rs               |  28 ++++++++
8 files changed, 551 insertions(+), 4 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `69f16017`） | linux SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1404 passed，4 ignored，0 failed。`omniplay` 執行檔 31 passed。log `docs/test-reports/.merge-PR-620.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #620 (UX-MERGED-MODE) as 6b7ff487; pushed main` |
