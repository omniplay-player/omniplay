# 測試報告：DEF-WIN-HOOKS

- **Issue／PR：** issue #465，PR #468（head `d2b21c4b`）
- **Review：** PASS（home 的 review，head `d2b21c4b`）
- **合併 commit：** `fd1daa62`（`tools/issue.py merge 468`）
- **版號線：** v0.11.0（pm 在 `17d6d5e1` 列入目標任務）
- **日期：** 2026-12-23

## 改動檔案（合併 commit 相對 main）

```
 .claude/settings.json             |   2 +-
 docs/workflow/hooks.md            |  10 +-
 tools/hooks/ask_guard.py          |   8 +-
 tools/hooks/common.py             |  46 ++--
 tools/hooks/display_guard.py      | 459 +++++++++++++++++++++++++++++++++++++-
 tools/hooks/stop_guard.py         |  16 +-
 tools/hooks/test_display_guard.py | 186 ++++++++++++++-
 tools/hooks/test_hooks_io.py      |  78 +++++++
```

- 修正 home（Windows）上 hook 沒有作用的問題。`python3` 在 home 是 Microsoft Store 的佔位程式，結束碼 49。
- `.claude/settings.json` 的 `display_guard` matcher 從 `Bash` 改成 `Bash|PowerShell`。
- `display_guard.py` 加上 Windows 與 PowerShell 指令的檢查。
- hook 讀 transcript 與輸入時指定 UTF-8。

## 檢查程序

1. 合併前確認 PR head 是 `d2b21c4b`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 第 1 次交接時，DEF-WIN-HOOKS 不是 0.11.0 的目標任務。platform 沒有用 `--force`，在 issue #465 留言並通知 lead 與 pm。pm 在 `17d6d5e1` 把它列入目標任務後才合併。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 468`。沒有用 `--force`。
6. 合併後在主 tree 執行 `tools/hooks/` 的 2 個測試檔。
7. 合併後把 3 個 Bash 指令的 JSON 直接送給 `tools/hooks/display_guard.py`，確認 Linux 的判定沒有變。指令只當作輸入，沒有執行。

改動只有 hook、設定與文件。`src`、`tests`、`cdm`、`Cargo.*` 沒有改，所以沒有執行 regress 與假資料實測。

## 結果

第 7 步：

| 送給 hook 的指令 | 判定 |
|---|---|
| `./target/release/omniplay browse --fake` | `deny` |
| `tools/headless.sh ./target/release/omniplay browse --fake` | 不擋 |
| `ls` | 不擋 |

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| hook 的測試 | 第 6 步 | `test_display_guard.py`：`Ran 54 tests`，`OK`。`test_hooks_io.py`：`Ran 6 tests`，`OK` |
| Linux 的 hook 行為不變 | 第 7 步 | 沒有加 `tools/headless.sh` 的指令照舊擋下 |
| build、test、clippy | `tools/issue.py merge 468`（platform-merge） | 都通過。合計 passed 1104＋29＝1133，failed 0（和前次相同）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-468.log` |
| PR 的 Actions | `gh pr checks 468` | `linux` pass（3m56s），`windows` pass（2m4s） |
| 合併與 push | 同 build | `MERGED PR #468` 為 `fd1daa62`，已 push main。作者都是 `wusung`。issue #465 已關閉 |

## 其他

- 合併後，主 tree 上所有 agent 的 hook 立刻改用新版。
- home 上 hook 是否生效，由 home 的 win-lead 確認。
- worktree 在 home，本機沒有要刪除的 worktree。
