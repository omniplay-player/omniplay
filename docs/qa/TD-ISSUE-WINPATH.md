# qa 報告：TD-ISSUE-WINPATH

- **Issue：** #466（PR #467）
- **合併 commit：** `51432544`（工具任務，0.10.0 切線後合併）。測試報告 `docs/test-reports/TD-ISSUE-WINPATH.md`（`53bf411c`）。
- **日期：** 2026-12-23
- **方式：** issue #466 的驗收條件 1～6。在 Linux 執行主 tree 的 `tools/test_issue.py`，再用 qa 自己寫的黑箱檢查呼叫 `check_local_paths` 與 `body_of`。同一份檢查也對合併前的 `tools/issue.py`（`51432544^1`）跑 1 次，確認檢查能分辨新舊版。
- **執行環境：** 主 tree 的 `tools/issue.py` 與 `tools/test_issue.py`，和 `51432544` 相同。每個案例用 1 個新的 Python 行程執行，`check_local_paths` 擋下時結束碼是 1。沒有送任何文字到 GitHub。

## 結果：PASS

| 條件 | 步驟 | 結果 |
|---|---|---|
| 6. 單元測試 | `python3 -I tools/test_issue.py`：`Ran 11 tests`，`OK` | PASS |
| 1. 擋下 Windows 家目錄 | 見下表的 1～3、13 | PASS |
| 1. 擋下 `USERPROFILE` 的值 | 見下表的 4～6 | PASS |
| 1. 錯誤訊息不變 | 擋下時都是 `issue.py: body has local path (line N): use ~/ or a file name`，結束碼 1。第 13 案例的 `N` 是 2，行號正確 | PASS |
| 2. 不誤擋 | 見下表的 9～12 | PASS |
| 3. UTF-8 | 見下方「UTF-8」 | PASS |
| 4. Linux 的檢查不變 | 見下表的 7、8 | PASS |

| # | 文字 | `USERPROFILE` | 新版 | 合併前 |
|---|---|---|---|---|
| 1 | `C:\Users\bob\x.log` | 不設 | 擋下 | 放行 |
| 2 | `c:/users/bob/x.log`（小寫） | 不設 | 擋下 | 放行 |
| 3 | `D:\USERS\Ann\a`（大寫） | 不設 | 擋下 | 放行 |
| 4 | `E:\Profiles\zed\tmp` | `E:\Profiles\zed` | 擋下 | 放行 |
| 5 | `E:/Profiles/zed/tmp` | `E:\Profiles\zed` | 擋下 | 放行 |
| 6 | `E:\Profiles\zed\tmp` | 不設 | 放行 | 放行 |
| 7 | Linux 家目錄（`/home` 底下的路徑） | 不設 | 擋下 | 擋下 |
| 8 | Linux 的 Claude Code scratchpad | 不設 | 擋下 | 擋下 |
| 9 | `https://example.com/C:/Users/x` | 不設 | 放行 | 放行 |
| 10 | `Users\x` 與 `Users/x` | 不設 | 放行 | 放行 |
| 11 | `%APPDATA%\omniplay` 與 `%LOCALAPPDATA%\omniplay` | 不設 | 放行 | 放行 |
| 12 | `~/Projects/x` | 不設 | 放行 | 放行 |
| 13 | 第 2 行有 `C:\Users\bob` | 不設 | 擋下（line 2） | 放行 |

- 第 6 案例：沒有設 `USERPROFILE`，而且路徑不在 `Users` 底下時放行。這符合「有設定時才比對」。

## UTF-8

- 用 `LC_ALL=C`、`python3 -X utf8=0` 模擬預設編碼不是 UTF-8 的環境（Windows 的情況）。
- body 是 UTF-8 的中文 1 行（16 個字元）。

| 輸入 | 新版 | 合併前 |
|---|---|---|
| body 檔 | 結束碼 0，讀到的文字和檔案的 UTF-8 位元組相同 | 結束碼 1，讀檔時出現例外 |
| stdin（`-`） | 結束碼 0，讀到的文字相同 | 結束碼 1，讀取時出現例外 |

## 其他

- 黑箱檢查只在 Linux 上執行。Windows 上的實際使用（home 的 win-lead 與 swe）沒有實測。
- 對合併前的版本執行時，要另外取出 `tools/hooks/roles.json`，`issue.py` 載入時會讀它。

## v0.11.0-rc.1 重測

- **版本：** v0.11.0-rc.1（`cb34ccc1`）
- 在 `release/v0.11.0` 的暫時 worktree 執行 `python3 -I -B tools/test_issue.py`：`Ran 13 tests`，`OK`。
- 判定：PASS。
