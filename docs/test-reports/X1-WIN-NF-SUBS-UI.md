# 測試報告：X1-WIN-NF-SUBS-UI

- **Issue／PR：** issue #876，PR #944（head `e14abdb6`）
- **Review：** PASS（PR #944，head `e14abdb6`）
- **合併 commit：** `5f96b8bb`（`tools/issue.py merge 944`）
- **日期：** 2026-12-26

## 改動檔案

```
 src/platform/windows/mfbrowse.rs  | 44 ++++++++++++++++++++++++++++++++++++++------
 src/platform/windows/mfcontent.rs | 13 +++++++++++--
2 files changed, 49 insertions(+), 8 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `e14abdb6`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1899 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-944.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #944 (X1-WIN-NF-SUBS-UI) as 5f96b8bb; pushed main` |
