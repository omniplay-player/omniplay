# 測試報告：TD-FMT-CLEANUP

- **Issue／PR：** issue #824，PR #826（head `aa605d53`）
- **Review：** PASS（PR #826，head `aa605d53`）
- **合併 commit：** `6464954d`（`tools/issue.py merge 826`）
- **日期：** 2026-12-25

## 改動檔案

```
 build.rs | 37 +++++++++++++++++++++++++++++--------
1 file changed, 29 insertions(+), 8 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `aa605d53`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 1681 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-826.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #826 (TD-FMT-CLEANUP) as 6464954d; pushed main` |
