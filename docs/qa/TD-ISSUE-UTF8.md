# qa 報告：TD-ISSUE-UTF8

- **Issue：** #481（PR #482）
- **合併 commit：** `5dd396c1`（0.11.0）
- **版本：** v0.11.0-rc.1（`cb34ccc1`）
- **日期：** 2026-12-23
- **判定：** Linux 範圍 PASS。Windows 的項目等 win-lead 在 home 的紀錄。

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

- 沒設 `PYTHONUTF8` 時讀中文：由 win-lead 在 home 用 `cb34ccc1` 確認，結果回來後補在本節。
