# 測試報告：Y-ADS-REQ2

- **Issue／PR：** issue #846，PR #849（head `aae69b25`）
- **Review：** PASS（PR #849，head `aae69b25`）
- **合併 commit：** `525751ca`（`tools/issue.py merge 849`）
- **日期：** 2026-12-25

## 改動檔案

```
 src/ui.rs            |  14 ++++++++
 src/youtube_media.rs | 137 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++----------
 src/youtube_open.rs  |  21 ++++++++++-
3 files changed, 153 insertions(+), 19 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `aae69b25`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1742 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-849.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=7.91`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #849 (Y-ADS-REQ2) as 525751ca; pushed main` |
