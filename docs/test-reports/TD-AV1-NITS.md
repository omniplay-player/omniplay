# 測試報告：TD-AV1-NITS

- **Issue／PR：** issue #799，PR #815（head `db16cfb8`）
- **Review：** PASS（PR #815，head `db16cfb8`）
- **合併 commit：** `fce0b5ff`（`tools/issue.py merge 815`）
- **日期：** 2026-12-25

## 改動檔案

```
 src/bench.rs  |  4 ++--
 src/engine.rs | 57 ++++++++++++++++++++++++++++++++++++++++++++++++++++++---
 src/ffdec.rs  | 21 ++++++++++++---------
3 files changed, 68 insertions(+), 14 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `db16cfb8`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1688 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-815.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=18.45`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #815 (TD-AV1-NITS) as fce0b5ff; pushed main` |
