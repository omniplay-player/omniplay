# 測試報告：DEF-NF-NO-LOGIN-EXIT

- **Issue／PR：** issue #856，PR #857（head `0c1273f5`）
- **Review：** PASS（PR #857，head `0c1273f5`）
- **合併 commit：** `c96be206`（`tools/issue.py merge 857`）
- **日期：** 2026-12-25

## 改動檔案

```
 src/bin/omniplay/commands/browse.rs | 26 ++++++++++++++++++++++++--
1 file changed, 24 insertions(+), 2 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `0c1273f5`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1748 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-857.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #857 (DEF-NF-NO-LOGIN-EXIT) as c96be206; pushed main` |
