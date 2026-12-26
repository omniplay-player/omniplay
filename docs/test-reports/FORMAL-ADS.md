# 測試報告：FORMAL-ADS

- **Issue／PR：** issue #952，PR #953（head `15ead12c`）
- **Review：** PASS（PR #953，head `15ead12c`）
- **合併 commit：** `7ed6cb16`（`tools/issue.py merge 953`）
- **日期：** 2026-12-26

## 改動檔案

```
 docs/formal/ads-current.cfg.txt |  34 ++++++
 docs/formal/ads.cfg             |  34 ++++++
 docs/formal/ads.md              | 238 +++++++++++++++++++++++++++++++++++++++++
 docs/formal/ads.tla             | 343 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
4 files changed, 649 insertions(+)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `15ead12c`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1906 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-953.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #953 (FORMAL-ADS) as 7ed6cb16; pushed main` |
