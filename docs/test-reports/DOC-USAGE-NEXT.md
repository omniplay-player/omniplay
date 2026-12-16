# 測試報告：DOC-USAGE-NEXT

- **Issue／PR：** issue #253，PR #254（head `f07ec16`）
- **Review：** PASS（issue #253 lead 留言）
- **合併 commit：** `e0dbc1f`（`tools/issue.py merge 254`）
- **版號線：** v0.4.0（文件）
- **日期：** 2026-12-16

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md | 11 +++++++----
 1 file changed, 7 insertions(+), 4 deletions(-)
```

4.5 節的換集說明改成 DEF-UX-NEXT-TRANSITION（`fcd15ac`）的行為。每句的程式依據列在 PR #254。

## 檢查程序

1. 合併前確認 PR head 是 `f07ec16`。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 254`。
3. 合併後在主 tree 執行 sttc lint。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 254`（platform-merge） | 都通過。lib 587 passed，4 ignored，0 failed。`omniplay` 執行檔 19 passed。log `docs/test-reports/.merge-PR-254.log` |
| 合併與 push | 同上 | `MERGED PR #254 (DOC-USAGE-NEXT) as e0dbc1f; pushed main` |
| docs | `sttc_lint docs/usage.md` | 0 筆（改前 0 筆） |
| release 分支 | `git ls-remote --heads origin 'release/v0.4*'` | 沒有。v0.4.0 還沒切線，不用 cherry-pick |

- 程式碼沒有改，不跑 regress 與 `--fake` 實測。
- `load_max` 是 18.21，本機有不屬於本專案的負載。依決定 79 採用。

## 沒有驗證的項目

- 說明和實際畫面是否一致：以 PR 的程式依據與 DEF-UX-NEXT-TRANSITION 的測試報告為準。
