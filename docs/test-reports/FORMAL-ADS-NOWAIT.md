# 測試報告：FORMAL-ADS-NOWAIT

- **Issue／PR：** issue #988，PR #998（head `4904d3b6`）
- **Review：** PASS（PR #998，head `4904d3b6`）
- **合併 commit：** `7ab8fc68`（`tools/issue.py merge 998`）
- **日期：** 2026-12-26

## 改動檔案

```
 docs/formal/ads-current.cfg.txt |  10 ++---
 docs/formal/ads.cfg             |   6 +--
 docs/formal/ads.md              | 134 ++++++++++++++++++++++++++++++++----------------------------
 docs/formal/ads.tla             |  67 +++++++++++++++---------------
4 files changed, 115 insertions(+), 102 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `4904d3b6`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2006 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-998.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #998 (FORMAL-ADS-NOWAIT) as 7ab8fc68; pushed main` |
