# 測試報告：DOC-BUILD-OUT-VARTMP

- **Issue／PR：** issue #1084，PR #1085（head `2e9fa180`）
- **Review：** PASS（PR #1085，head `2e9fa180`）
- **合併 commit：** `b9933553`（`tools/issue.py merge 1085`）
- **日期：** 2026-12-27

## 改動檔案

```
 docs/workflow/issues.md | 7 +++++++
1 file changed, 7 insertions(+)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `2e9fa180`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2193 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1085.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1085 (DOC-BUILD-OUT-VARTMP) as b9933553; pushed main` |
