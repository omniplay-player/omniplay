# 測試報告：DEF-ATV-START-RELEASE

- **Issue／PR：** issue #1062，PR #1069（head `3a457de3`）
- **Review：** PASS（PR #1069，head `3a457de3`）
- **合併 commit：** `3d731988`（`tools/issue.py merge 1069`）
- **日期：** 2026-12-27

## 改動檔案

```
 docs/usage.md             |   7 +++-
 src/appletv_play.rs       |  67 ++++++++++++++++++++++++++---------
 src/appletv_play/tests.rs | 127 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++--------
 tools/nflease.py          |  17 +++++++--
 tools/test_nflease.py     |  27 ++++++++++++--
5 files changed, 208 insertions(+), 37 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `3a457de3`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2180 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1069.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=24.08`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #1069 (DEF-ATV-START-RELEASE) as 3d731988; pushed main` |
