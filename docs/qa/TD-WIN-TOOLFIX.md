# qa 報告：TD-WIN-TOOLFIX

- **Issue：** #500（PR #501，含 TD-ISSUE-VIEW-BODY #486）
- **合併 commit：** `a65fdac1`（0.13.0）。測試報告 commit `cb6fe42d`。
- **日期：** 2026-12-23
- **方式：** Linux。用 `git archive` 取出合併前 `2249e88e` 與合併後 `a65fdac1`，在暫時目錄執行。沒有出版，沒有開 tab，沒有寫 GitHub。
- **判定：** PASS（Linux）。Windows 的結果由 win-lead 確認。

## 結果

| 條件 | 結果 | 判定 |
|---|---|---|
| 修改後的測試通過 | `a65fdac1`：`test_agent_close` 3、`test_agent_tab` 15、`test_issue` 21、`test_patrol` 26、`test_release` 29、`test_display_guard` 65、`test_hooks_io` 15，都 OK。`test_nflease` 48：第 1 次 1 個 error，當時同時在 build。之後重跑 2 次都 `OK (skipped=2)` | PASS |
| 新測試在修改前失敗 | 新的測試檔放到 `2249e88e` 執行：`test_agent_close`（Windows 路徑、UTF-8 log、`NF_WORKSPACE`）、`test_issue` 3 個（`view`）、`test_patrol` 3 個、`test_release`（Windows 拒絕等）都失敗。`test_nflease` 在舊程式也 OK（只改測試） | PASS |
| `release.py` 在 Windows 不做任何事 | `__main__` 一開始在 `win32` 就 `RELEASE FAIL`（「出版只在 Linux 做」）。測試 `Windows.test_every_command_is_refused` 對每個指令都檢查 | PASS（Linux 上只看測試與程式） |
| Linux 的 `release.py` 不變 | 主 tree 執行 `release.py status`：新舊程式的輸出完全相同 | PASS |
| `issue.py view` | 見 `docs/qa/TD-ISSUE-VIEW-BODY.md` | PASS |
| workspace 與路徑 | `agent_close.py`、`patrol.py` 改用 `NF_WORKSPACE`（預設 `w1A`）。worktree 的路徑比對接受 `\`。這台電腦沒有設 `NF_WORKSPACE`，行為和原本相同 | PASS |
| 排除 `test_release.py` | workflow 的 windows job 仍然跳過這個檔 | PASS |

## 沒有驗證的項目

- Windows（home）清掉 `PYTHONUTF8` 後的結果。
- PR #501 的 CI 沒有跑 Python 測試，因為分支早於 TD-WIN-CI-IMPL。合併後的 main CI 在寫報告時還在跑。

## v0.13.0-rc.1

- **版本：** v0.13.0-rc.1（`e17f1cf9`）
- 在 `release/v0.13.0` 的暫時 worktree 執行 8 個測試檔，都 OK：`test_agent_close` 3、`test_agent_tab` 15、`test_issue` 21、`test_nflease` 48、`test_patrol` 26、`test_release` 29、`test_display_guard` 65、`test_hooks_io` 15。
- main CI（run 51375040181）：windows job 的 Python 7 個檔都 OK（含 `test_agent_close`、`test_patrol`、`test_nflease`）。
- 判定：PASS（Linux 與 CI 的 windows job）。home 的實測由 win-lead 確認。

## v0.13.0-rc.2

- **版本：** v0.13.0-rc.2（`0c4e0dbc`）
- rc.1 到 rc.2 之間，`tools/` 與 `.github/` 沒有變更（`git diff --stat e17f1cf9 0c4e0dbc` 沒有輸出）。
- 在 `release/v0.13.0` 的暫時 worktree 執行 8 個測試檔，都 OK：`test_agent_close` 3、`test_agent_tab` 15、`test_issue` 21、`test_nflease` 48、`test_patrol` 26、`test_release` 29、`test_display_guard` 65、`test_hooks_io` 15。
- main CI（run 51385257710）：windows job 的 Python 7 個檔都 OK。
- 判定：PASS（Linux 與 CI 的 windows job）。home 的實測由 win-lead 確認。
