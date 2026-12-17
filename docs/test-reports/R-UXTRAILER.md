# 測試報告：R-UXTRAILER

- **Issue／PR：** issue #348，PR #349（head `12da27d0`）
- **Review：** PASS（issue #348 lead 留言）
- **合併 commit：** `b840bb76`（`tools/issue.py merge 349 --force`）
- **版號線：** 不屬於任何版本。這是研究文件。lead 同意用 `--force` 合併，不 pick 到 release 線
- **日期：** 2026-12-18

## 改動檔案（合併 commit 相對 main）

```
 docs/ux-flow/research-trailer.md | 213 +++
```

研究選片畫面的預告片：格式、加密、license 與播放名額、資料來源、實作範圍、建議。結論見文件的「總表」與第 6 節。要 qa 觀察的項目在第 7 節。

## 檢查程序

1. 合併前確認 PR head 是 `12da27d0`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 等 PR 的 Actions（`linux`、`windows`）都通過。
3. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 用 `sttc_lint.mjs` 檢查文件，用 `rg -c` 確認沒有家目錄與 scratchpad 的完整路徑。
5. 執行 `tools/issue.py merge 349 --force`。

只改文件，執行檔不變，所以不跑 regress。platform 沒有送服務的請求。

## 結果

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. 回答研究問題 1～6 | 讀文件 | 6 個問題都有結論與來源。不確定的項目標 [不確定] 或 [待觀察] |
| 2. qa 觀察清單 | 文件第 7 節 | T-1～T-5。pm 已登錄 T-1～T-4，T-5 不做 |
| 3. sttc | `sttc_lint.mjs` | `0 finding(s)` |
| 本機路徑 | `rg -c` | 0 筆 |
| PR 的 Actions | `gh pr checks 349` | `linux` pass（3m53s），`windows` pass（2m6s） |
| build、test、clippy | `tools/issue.py merge 349 --force`（platform-merge） | 第 2 次都通過。lib 824 passed，4 ignored，0 failed。log `docs/test-reports/.merge-PR-349.log` |
| 合併與 push | 同上 | `MERGED PR #349 (R-UXTRAILER) as b840bb76; pushed main`。作者都是 `wusung` |

## 第 1 次合併失敗

第 1 次執行 `issue.py merge` 時，`subs_twterms::tests::twterms_speed` 失敗：1500 句字幕用了 52.1 ms，上限是 50 ms。其他 823 個測試都通過。當時的負載是 38.54。

這個 PR 只改文件，所以失敗和 PR 無關。platform 用 `tools/lowload.sh --max 20 --hold 30` 等負載降下來，再合併 1 次。第 2 次開始時負載是 14.74，全部通過。

這個計時測試在負載高時可能失敗。之後再發生時，lead 決定要不要放寬上限。

## 其他

- swe-177 的 scratchpad 沒有 build 產物，不用清理。
