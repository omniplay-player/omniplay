# 測試報告：TD-LOWLOAD-LOAD-FIRST

- **Issue／PR：** issue #911，PR #914（head `b9826148`）
- **Review：** PASS（PR #914，head `b9826148`）
- **合併 commit：** `15a1c254`（`tools/issue.py merge 914`）
- **日期：** 2026-12-26

## 改動檔案

```
 tools/lowload.sh      |  38 ++++++++----
 tools/test_lowload.py | 225 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
2 files changed, 252 insertions(+), 11 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `b9826148`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1828 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-914.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #914 (TD-LOWLOAD-LOAD-FIRST) as 15a1c254; pushed main` |
