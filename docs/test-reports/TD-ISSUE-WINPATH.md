# 測試報告：TD-ISSUE-WINPATH

- **Issue／PR：** issue #466，PR #467（head `a7bb962f`）
- **Review：** PASS（PR #467 第 2 輪 review，head `a7bb962f`）
- **合併 commit：** `51432544`（`tools/issue.py merge 467`）
- **版號線：** 0.10.0 切線後合併（工具任務）
- **日期：** 2026-12-23

## 改動檔案（合併 commit 相對 main）

```
 tools/issue.py      | 30 ++++++++++++++++++----
 tools/test_issue.py | 71 +++++++++++++++++++++++++++++++++++++++++++++++------
```

- `check_local_paths` 也擋下 Windows 的家目錄路徑：`<磁碟代號>:\Users\<名稱>` 與 `<磁碟代號>:/Users/<名稱>`，大小寫不分。
- 有設定 `USERPROFILE` 時，也擋下它的值。分隔符號 `\` 與 `/` 都認得。
- URL 裡的路徑、沒有磁碟代號的相對路徑、沒有展開的 `%APPDATA%` 寫法不擋。
- body 檔與 stdin 一律用 UTF-8 讀。

## 檢查程序

1. 合併前確認 PR head 是 `a7bb962f`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 收到交接時，0.10.0 還沒切線，本任務也不是 0.10.0 的目標任務。照 pm 的切線交接單，platform 先切 0.10.0（`0549f868`），切線後才合併。
3. 收到交接時 2 個 check 都是 pending。合併前確認 2 個 check 都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 467`。沒有用 `--force`。
6. 合併後在主 tree 執行 `python3 -I tools/test_issue.py`。

改動只有 `tools/` 的 2 個檔。`src`、`tests`、`cdm`、`Cargo.*` 沒有改，所以沒有執行 regress 與假資料實測。

## 結果

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. 擋下 Windows 家目錄與 `USERPROFILE` | 第 6 步 | 通過 |
| 2. 不誤擋 URL、相對路徑、`%APPDATA%` | 第 6 步 | 通過 |
| 3. body 檔與 stdin 用 UTF-8 | 第 6 步（中文 body 檔的測試） | 通過 |
| 4、6. 現有檢查與測試不變，全部通過 | 第 6 步 | `Ran 11 tests`，`OK` |
| build、test、clippy | `tools/issue.py merge 467`（platform-merge） | 都通過。合計 passed 1104＋29＝1133，failed 0（和前次相同）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-467.log` |
| PR 的 Actions | `gh pr checks 467` | `linux` pass（3m23s），`windows` pass（2m11s） |
| 合併與 push | 同 build | `MERGED PR #467` 為 `51432544`，已 push main。作者都是 `wusung`。issue #466 已關閉 |

## 其他

- 合併後，platform 送出的 issue 留言也經過新的檢查。
- worktree `TD-ISSUE-WINPATH-swe-234` 已刪除，分支保留。
