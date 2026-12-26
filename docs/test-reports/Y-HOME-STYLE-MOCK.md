# 測試報告：Y-HOME-STYLE-MOCK

- **Issue／PR：** issue #1012，PR #1022（head `06a05beb`）
- **Review：** PASS（PR #1022，head `06a05beb`）
- **合併 commit：** `0601f58a`（`tools/issue.py merge 1022`）
- **日期：** 2026-12-27

## 改動檔案

```
 docs/design/Y-HOME-STYLE-MOCK.html                              | 434 ++++++++++++++++++++++++++++
 .../design/confirmations/Y-HOME-STYLE-MOCK-20261227-003217.json |  79 +++++
2 files changed, 513 insertions(+)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `06a05beb`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2081 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1022.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1022 (Y-HOME-STYLE-MOCK) as 0601f58a; pushed main` |
