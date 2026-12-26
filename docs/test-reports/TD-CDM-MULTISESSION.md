# 測試報告：TD-CDM-MULTISESSION

- **Issue／PR：** issue #1031，PR #1032（head `84c49848`）
- **Review：** PASS（PR #1032，head `84c49848`）
- **合併 commit：** `2ff33772`（`tools/issue.py merge 1032`）
- **日期：** 2026-12-27

## 改動檔案

```
 src/cdm.rs | 367 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++------
1 file changed, 341 insertions(+), 26 deletions(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `84c49848`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2095 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1032.log` |
| regress | 合併前後兩個執行檔比對：`summary pass=16 diff=0`。`load_max=21.83`，`lowload=1`（決定 79） |
| 合併與 push | `MERGED PR #1032 (TD-CDM-MULTISESSION) as 2ff33772; pushed main` |

## 備註

- 本機 regress 用 Sintel 測試內容，沒有播 Netflix 或 Disney+。
- Netflix 與 Disney+ 的 CDM 實測由 qa 做，因為只有 qa 有租約。
- PR 內文是第 1 版，寫「Drop 先關閉所有 session」。正確內容在 PR 的更新留言：Drop 只 destroy。
