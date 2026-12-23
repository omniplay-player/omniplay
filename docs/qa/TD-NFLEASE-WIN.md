# qa 報告：TD-NFLEASE-WIN

- **Issue：** #469（PR #473）
- **合併 commit：** `156ad297`（0.11.0）
- **版本：** v0.11.0-rc.1（`cb34ccc1`）
- **日期：** 2026-12-23
- **判定：** PASS（Linux 範圍與 home）

## Linux 的結果

| 條件 | 步驟 | 結果 |
|---|---|---|
| 回歸測試 | `release/v0.11.0` 的暫時 worktree 執行 `python3 -I -B tools/test_nflease.py`：`Ran 48 tests`，`OK`。合併後的主 tree 也是 48 個，`OK` | PASS |
| 既有斷言不改 | `git diff 156ad297^1 156ad297 -- tools/test_nflease.py` 刪除的行只有 1 行：讀 `roles.json` 時加上 `encoding="utf-8"`。沒有刪除斷言 | PASS |
| hook | `tools/hooks/test_display_guard.py`：`Ran 65 tests`，`OK`（含擋 `receive`、`withdraw` 的測試） | PASS |
| 本機實際使用 | 主 tree（合併後）執行 `nflease.py status`：正常列出 Netflix 與 Disney+ 的持有者（都是 `none`）與試用名額。沒有實際發放或歸還租約 | PASS |

## Windows（home）

引用 issue #469 的 win-lead 留言。**電腦：** home（Windows 11，組建 22621），commit `cb34ccc1`，由 win-lead 在 2026-12-23 執行。用暫時的 `NF_LEASE_DIR`，不播放。qa 沒有在 Windows 執行。

| 項目 | 結果 |
|---|---|
| 沒有票時 `run`（Netflix 與 `--service disney`） | `LEASE FAIL no ticket`，結束碼 1，子指令沒有執行 |
| home 上的 `grant`、`revoke`、`collect`、`confirm` | 拒絕：只在 lead 的電腦執行，結束碼 1 |
| 在 pane 中執行 `receive` | 拒絕，結束碼 1 |
| agent 用 Bash 執行 `receive`、用 PowerShell 執行 `withdraw` | hook 擋下 |
| `test_nflease.py` | 48 個，OK，略過 34 個（Linux 專用） |

- **沒有驗：** 2 台電腦之間的 `ssh` 與租約流程，有票時的播放、到期與收回。這些在 X1-WIN-T3P 實測，不擋本版。
- **判定：** PASS（Linux 與 home 的不播放項目）。
