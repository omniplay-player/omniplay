# 測試報告：FORMAL-ADS-MIDROLL

- **Issue／PR：** issue #958，PR #961（head `ae90c7b0`）
- **Review：** PASS（PR #961，head `ae90c7b0`）
- **合併 commit：** `5f6dba3b`（`tools/issue.py merge 961`）
- **日期：** 2026-12-26

## 改動檔案

```
 docs/formal/ads-current.cfg.txt |  13 +++-
 docs/formal/ads.cfg             |  14 +++-
 docs/formal/ads.md              | 134 ++++++++++++++++++++++++---------
 docs/formal/ads.tla             | 246 ++++++++++++++++++++++++++++++++++++++++--------------------
4 files changed, 284 insertions(+), 123 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `ae90c7b0`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1918 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-961.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #961 (FORMAL-ADS-MIDROLL) as 5f6dba3b; pushed main` |
