# 測試報告：Y-FORMATS

- **Issue／PR：** issue #780，PR #794（head `7694e8fd`）
- **Review：** PASS（PR #794，head `7694e8fd`）
- **合併 commit：** `a38804f7`（`tools/issue.py merge 794`）
- **日期：** 2026-12-25

## 改動檔案

```
 build.rs            |  4 ++--
 ffi/av.h            |  1 +
 src/engine.rs       | 11 +++++++----
 src/ffdec.rs        | 50 ++++++++++++++++++++++++++++++++++++++++++++++++++
 src/mp4.rs          | 45 +++++++++++++++++++++++++++++++++++++++++----
 src/youtube_play.rs | 59 +++++++++++++++++++++++++++++++++++++++++++++++++++++------
6 files changed, 154 insertions(+), 16 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `7694e8fd`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1653 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-794.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=3.85`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #794 (Y-FORMATS) as a38804f7; pushed main` |
