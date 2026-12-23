# qa 報告：TD-ISSUE-UTF8

- **Issue：** #481（PR #482）
- **合併 commit：** `5dd396c1`（0.11.0）
- **版本：** v0.11.0-rc.1（`cb34ccc1`）
- **日期：** 2026-12-23
- **判定：** PASS（Linux 範圍與 home）

## Linux 的結果

| 條件 | 步驟 | 結果 |
|---|---|---|
| 測試 | `release/v0.11.0` 的暫時 worktree 執行 `python3 -I -B tools/test_issue.py`：`Ran 13 tests`，`OK`。合併後的主 tree 也是 13 個，`OK` | PASS |
| 既有測試不改 | `git diff 5dd396c1^1 5dd396c1 -- tools/test_issue.py` 刪除的行只有檔頭說明的 2 行，沒有刪除斷言 | PASS |
| 路徑檢查不變 | qa 的黑箱腳本（TD-ISSUE-WINPATH 用的同一份）：13 個路徑案例與 2 個 UTF-8 案例都符合，`bad 0` | PASS |
| `view` 的輸出不變 | `issue.py view 485` 在 `LC_ALL=C`、`PYTHONUTF8=0` 下與一般環境下的輸出逐位元組相同（76 行） | PASS |

- 改動：`run`、合併用的 `subprocess` 與讀寫的檔案都指定 UTF-8，`main()` 把 stdout、stderr 設成 UTF-8。
- 限制：Linux 上舊版在 `LC_ALL=C`、`PYTHONUTF8=0` 下也能正確讀中文，結束碼 0。Windows 的失敗無法在 Linux 重現，所以 Linux 只驗行為不變。

## Windows（home）

- 引用 issue #481 的 win-lead 留言。**電腦：** home（Windows 11，組建 22621），commit `cb34ccc1`，由 win-lead 在 2026-12-23 執行。qa 沒有在 Windows 執行。
- 清掉 `PYTHONUTF8` 與 `PYTHONIOENCODING`，系統預設編碼是 cp950。
- 讀：`issue.py view 474` 結束碼 0。輸出可以用嚴格的 UTF-8 解碼，沒有取代字元，和 `gh` 取得的全文一致。
- 寫：win-lead 在同樣的環境用 `issue.py comment` 貼出本批留言，讀回的內文完整。
- `test_issue.py`：13 個，OK。
- **判定：** PASS（Linux 與 home）。
