# 測試報告：Y-SCROLL-MOMENTUM

- **Issue／PR：** issue #904，PR #907（head `70e4e35c`）
- **Review：** PASS（PR #907，head `70e4e35c`）
- **合併 commit：** `15a857e7`（`tools/issue.py merge 907`）
- **日期：** 2026-12-26

## 改動檔案

```
 docs/design/Y-SCROLL-MOMENTUM.md | 112 +++++++++++++++++++++++
 docs/usage.md                    |  14 +--
 src/browse.rs                    |  20 +++--
 src/browse_scroll.rs             | 288 +++++++++++++++++++++++++++++++++++++++++++++++------------
 src/browse_youtube.rs            |  21 +++--
5 files changed, 374 insertions(+), 81 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `70e4e35c`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1832 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-907.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #907 (Y-SCROLL-MOMENTUM) as 15a857e7; pushed main` |
