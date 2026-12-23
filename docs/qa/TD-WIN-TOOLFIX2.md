# qa 報告：TD-WIN-TOOLFIX2

- **Issue：** #503（PR #507）
- **合併 commit：** `b87609a4`（0.14.0）。測試報告 commit `a8b995c5`。
- **版本：** v0.14.0-rc.1（`8c028fb5`）
- **日期：** 2026-12-24
- **判定：** PASS（Linux 與 CI）。Windows 的實機確認由 win-lead 執行，本報告不含。

## 方式

- 從 `release/v0.14.0`（`8c028fb5`）建暫時的 worktree，在 worktree 執行測試。
- CI：GitHub Actions run 51395098173，commit `8c028fb5`，linux 與 windows 2 個 job 都是 success。
- 本機：`python3 -I tools/<測試>.py`，逐一執行。

## 結果

| 驗收項目 | 結果 | 判定 |
|---|---|---|
| CI linux job 用 `fetch-depth: 0` | `.github/workflows/build.yml` 第 24 行是 `fetch-depth: 0`。CI log 的 checkout 參數也是 `fetch-depth: 0` | PASS |
| 2 個相容性測試實際執行 | CI linux log：`test_same_as_before (__main__.Compat.test_same_as_before) ... ok`，`test_02_old_process (__main__.Trial.test_02_old_process)` 的結果是 `ok`。2 個都不是 skipped。`test_nflease.py` 的結果是 `Ran 52 tests`、`OK`，沒有 skipped | PASS |
| `patrol.py` 在 Windows 停用卡住測試的檢查並印出原因 | `tools/patrol.py` 在 `sys.platform == "win32"` 時印 `patrol: HUNG check is off on Windows (it needs ps and /proc)`。測試 `Windows.test_main_on_windows` 檢查這行，本機通過。CI windows job 的 `test_patrol.py`：`Ran 27 tests`、`OK` | PASS |
| hook 與 `nflease.py` 認 `NF_ROLES_FILE`，只影響通知 | `test_nflease.py RolesFile` 4 個測試都通過，含 `test_role_names_and_trial_qa_stay_from_the_repo`、`test_unusable_file_counts_as_unset`。`test_hooks_io.py RolesFile` 6 個測試都通過，含 `test_display_guard_decides_the_same` | PASS |
| 沒有設 `NF_ROLES_FILE` 時不變 | 本機沒有設這個變數。各工具的測試都通過 | PASS |

本機測試結果（release worktree）：

| 測試 | 結果 |
|---|---|
| `tools/hooks/test_display_guard.py` | Ran 98 tests，OK |
| `tools/hooks/test_hooks_io.py` | Ran 21 tests，OK |
| `tools/test_agent_close.py` | Ran 3 tests，OK |
| `tools/test_agent_tab.py` | Ran 15 tests，OK |
| `tools/test_issue.py` | Ran 21 tests，OK |
| `tools/test_nflease.py` | Ran 52 tests，OK |
| `tools/test_patrol.py` | Ran 27 tests，OK |
| `tools/test_release.py` | Ran 29 tests，OK |

CI windows job：`test_nflease.py` 是 `Ran 52 tests`、`OK (skipped=34)`。略過的是只在 Linux 執行的測試（flock、/proc、sh）。

## 沒有驗證的項目

- Windows 實機上執行 `patrol.py`、hook 與 `nflease.py`。由 win-lead 確認。
