# 測試報告：R-DSN-PROGRESS

- **Issue／PR：** issue #356，PR #357（head `fa6eb52f`）
- **Review：** PASS（issue #356 lead 留言）
- **合併 commit：** `2b340513`（`tools/issue.py merge 357 --force`）
- **版號線：** 不屬於任何版本。這是研究文件。lead 同意用 `--force` 合併，不 pick 到 release 線
- **日期：** 2026-12-18

## 改動檔案（合併 commit 相對 main）

```
 docs/disney/research-progress.md | 297 +++
```

研究 Disney+ 讀回觀看進度的方法：端點與欄位、網頁版是否送這些請求、現有回應中沒有讀的欄位、要加的請求、要用帳號觀察的項目、實作範圍。結論見 PR #357 的內文與文件第 6 節。

## 檢查程序

1. 合併前確認 PR head 是 `fa6eb52f`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。PR 的 Actions（`linux`、`windows`）都通過。
2. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
3. 用 `sttc_lint.mjs` 檢查文件，用 `rg -c` 確認沒有家目錄與 scratchpad 的完整路徑。
4. 執行 `tools/issue.py merge 357 --force`。

只改文件，執行檔不變，所以不跑 regress。platform 沒有送服務的請求。

## 結果

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. 回答研究問題 1～6 | 讀文件 | 第 1～6 節對應 6 個問題，各有來源。第 0 節列來源與標記，第 7 節是查證紀錄 |
| 2. 觀察清單 | issue #356 的留言 | O1～O6 已在 issue 留言 |
| 3. sttc | `sttc_lint.mjs` | `0 finding(s)` |
| 本機路徑 | `rg -c` | 0 筆 |
| PR 的 Actions | `gh pr checks 357` | `linux` pass（3m14s），`windows` pass（1m59s） |
| build、test、clippy | `tools/issue.py merge 357 --force`（platform-merge） | 第 2 次都通過。lib 860 passed，4 ignored，0 failed。log `docs/test-reports/.merge-PR-357.log` |
| 合併與 push | 同上 | `MERGED PR #357 (R-DSN-PROGRESS) as 2b340513; pushed main`。作者都是 `wusung` |

## 第 1 次合併失敗

第 1 次執行 `issue.py merge` 時，`subs_twterms::tests::twterms_speed` 失敗：1500 句字幕用了 55.0 ms，上限是 50 ms。其他 859 個測試都通過。當時的負載是 72.89。

這個 PR 只改文件，所以失敗和 PR 無關。platform 用 `tools/lowload.sh --max 20 --hold 30` 等負載降下來，再合併 1 次。第 2 次開始時負載是 13.56，全部通過。R-UXTRAILER 也發生過同樣的失敗。platform 已在 issue #353 請 lead 決定要不要放寬上限。

## 其他

- qa 不用實測：只改文件。O1～O6 的帳號觀察由 lead 與 pm 排定。
- swe-181 的 worktree 已刪除（分支保留）。它的 scratchpad 沒有 build 產物，不用清理。
