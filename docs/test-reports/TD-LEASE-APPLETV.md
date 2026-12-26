# 測試報告：TD-LEASE-APPLETV

- **Issue／PR：** issue #1006，PR #1007（head `c4ccc9dd`）
- **Review：** PASS（PR #1007，head `c4ccc9dd`）
- **合併 commit：** `746bb465`（`tools/issue.py merge 1007`）
- **日期：** 2026-12-26

## 改動檔案

```
 tools/nflease.py      |  32 ++++++++++++--------
 tools/test_nflease.py | 113 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++-----
2 files changed, 125 insertions(+), 20 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `c4ccc9dd`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2028 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1007.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1007 (TD-LEASE-APPLETV) as 746bb465; pushed main` |
