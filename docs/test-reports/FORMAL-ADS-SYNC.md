# 測試報告：FORMAL-ADS-SYNC

- **Issue／PR：** issue #965，PR #968（head `2ee078fb`）
- **Review：** PASS（PR #968，head `2ee078fb`）
- **合併 commit：** `34b64b80`（`tools/issue.py merge 968`）
- **日期：** 2026-12-26

## 改動檔案

```
 docs/formal/ads-current.cfg.txt |  8 +++---
 docs/formal/ads.cfg             |  3 +-
 docs/formal/ads.md              | 92 ++++++++++++++++++++++++++++++++-----------------------------
 docs/formal/ads.tla             |  4 ++-
4 files changed, 57 insertions(+), 50 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `2ee078fb`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1942 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-968.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #968 (FORMAL-ADS-SYNC) as 34b64b80; pushed main` |
