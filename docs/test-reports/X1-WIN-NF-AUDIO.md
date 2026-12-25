# 測試報告：X1-WIN-NF-AUDIO

- **Issue／PR：** issue #640，PR #643（head `5c15caf3`）
- **Review：** PASS（PR #643，head `5c15caf3`）
- **合併 commit：** `7029520c`（`tools/issue.py merge 643`）
- **日期：** 2026-12-25

## 改動檔案

```
 docs/platforms/windows/browse-play.md |   8 ++--
 src/platform/windows/mfbrowse.rs      | 134 +++++++++++++++++++++++++++++++++++++-----------------
 src/platform/windows/mfcontent.rs     | 132 +++++++++++++++++++++++++++++++++++++++++++++++------
 src/platform/windows/mfmedia.rs       |   4 +-
4 files changed, 217 insertions(+), 61 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `5c15caf3`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1602 passed，6 ignored，0 failed。log `docs/test-reports/.merge-PR-643.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #643 (X1-WIN-NF-AUDIO) as 7029520c; pushed main` |
