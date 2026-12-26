# 測試報告：TD-NFLEASE-X1

- **Issue／PR：** issue #945，PR #948（head `417406ce`）
- **Review：** PASS（PR #948，head `417406ce`）
- **合併 commit：** `da494507`（`tools/issue.py merge 948`）
- **日期：** 2026-12-26

## 改動檔案

```
 handoff/NETFLIX-SESSION.md |   6 +-
 tools/nflease.py           | 220 +++++++++++++++++++++++++++++++++++------------------------------
 tools/test_nflease.py      | 108 ++++++++++++++++++++++++++++++--
3 files changed, 225 insertions(+), 109 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `417406ce`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1899 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-948.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #948 (TD-NFLEASE-X1) as da494507; pushed main` |
