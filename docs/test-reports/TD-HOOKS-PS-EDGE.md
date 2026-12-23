# 測試報告：TD-HOOKS-PS-EDGE

- **Issue／PR：** issue #470，PR #472（head `5a643583`）
- **Review：** PASS（PR #472 第 3 輪 review，head `5a643583`）
- **合併 commit：** `275f2d0f`（`tools/issue.py merge 472`）
- **版號線：** v0.11.0（pm 在 `80f3fc9d` 列入目標任務）
- **日期：** 2026-12-23

## 改動檔案（合併 commit 相對 main）

```
 tools/hooks/display_guard.py      | 69 ++++++++++++++++++++++++++++--------
 tools/hooks/test_display_guard.py | 74 +++++++++++++++++++++++++++++++++++++++
 tools/hooks/test_hooks_io.py      |  6 ++++
```

- 解析指令之前，把 `\r\n` 與單獨的 `\r` 都換成 `\n`。
- `ps_harmless` 檢查 git 指令時，也看有引號的參數。
- Linux 的 `test-hls` 和其他 `test-*` 指令同樣處理：要加 `tools/headless.sh` 字首。

## 檢查程序

1. 合併前確認 PR head 是 `5a643583`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 第 1 次交接時，TD-HOOKS-PS-EDGE 不是 0.11.0 的目標任務。platform 在 issue #470 留言並通知 lead 與 pm。pm 在 `80f3fc9d` 把它列入目標任務後才合併。lead 之後也更正為照一般流程合併。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 472`。沒有用 `--force`。
6. 合併後在主 tree 執行 `python3 -I -B tools/hooks/test_display_guard.py` 與 `python3 -I -B tools/hooks/test_hooks_io.py`。
7. 合併後把 4 個 Bash 指令的 JSON 直接送給 `tools/hooks/display_guard.py`。指令只當作輸入，沒有執行。

改動只有 `tools/hooks/` 的 3 個檔。`src`、`tests`、`cdm`、`Cargo.*` 沒有改，所以沒有執行 regress 與假資料實測。

## 結果

第 7 步：

| 送給 hook 的指令 | 判定 |
|---|---|
| `git status`、CR、`./target/release/omniplay browse --fake` | `deny` |
| `./target/release/omniplay test-hls 20` | `deny` |
| `tools/headless.sh ./target/release/omniplay test-hls 20` | 不擋 |
| `git commit -m "omniplay browse note" -- f` | 不擋 |

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. 單獨的 CR 當成換行 | 第 6、7 步 | 擋下 |
| 2. git 的引號參數 | 第 6、7 步 | 測試通過。一般的 `git commit -m` 不擋 |
| 3. `test-hls` 要加 `tools/headless.sh` | 第 6、7 步 | 沒有加的擋下，有加的不擋 |
| 5、6. 測試 | 第 6 步 | `test_display_guard.py`：`Ran 62 tests`，`OK`。`test_hooks_io.py`：`Ran 7 tests`，`OK` |
| build、test、clippy | `tools/issue.py merge 472`（platform-merge） | 都通過。合計 passed 1104＋29＝1133，failed 0（和前次相同）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-472.log` |
| PR 的 Actions | `gh pr checks 472` | `linux` pass（3m29s），`windows` pass（1m31s） |
| 合併與 push | 同 build | `MERGED PR #472` 為 `275f2d0f`，已 push main。作者都是 `wusung`。issue #470 已關閉 |

## 其他

- 合併時 `lowload=0`（`load_max` 55.52）。build、test、clippy 仍然通過。
- 合併後，主 tree 上所有 agent 的 hook 立刻改用新版。
- worktree `TD-HOOKS-PS-EDGE-swe-235` 已刪除，分支保留。
