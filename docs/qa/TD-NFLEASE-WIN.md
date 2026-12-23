# qa 報告：TD-NFLEASE-WIN

- **Issue：** #469（PR #473）
- **合併 commit：** `156ad297`（0.11.0）
- **版本：** v0.11.0-rc.1（`cb34ccc1`）
- **日期：** 2026-12-23
- **判定：** Linux 範圍 PASS。Windows 的項目等 win-lead 在 home 的紀錄。

## Linux 的結果

| 條件 | 步驟 | 結果 |
|---|---|---|
| 回歸測試 | `release/v0.11.0` 的暫時 worktree 執行 `python3 -I -B tools/test_nflease.py`：`Ran 48 tests`，`OK`。合併後的主 tree 也是 48 個，`OK` | PASS |
| 既有斷言不改 | `git diff 156ad297^1 156ad297 -- tools/test_nflease.py` 刪除的行只有 1 行：讀 `roles.json` 時加上 `encoding="utf-8"`。沒有刪除斷言 | PASS |
| hook | `tools/hooks/test_display_guard.py`：`Ran 65 tests`，`OK`（含擋 `receive`、`withdraw` 的測試） | PASS |
| 本機實際使用 | 主 tree（合併後）執行 `nflease.py status`：正常列出 Netflix 與 Disney+ 的持有者（都是 `none`）與試用名額。沒有實際發放或歸還租約 | PASS |

## Windows（home）

- 不播放的驗收項目：由 win-lead 在 home 用 `cb34ccc1` 確認，結果回來後補在本節。
- 真的播放不在本任務，在 X1-WIN-T3P。
