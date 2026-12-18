# 測試報告：DEF-AGENT-TAB-READY-2

- **Issue／PR：** issue #373，PR #375（head `7ada020b`）
- **Review：** PASS（issue #373 lead 留言）
- **合併 commit：** `f1ca2f2c`（`tools/issue.py merge 375 --force`）
- **版號線：** 不屬於任何版本。這是開發工具的修正。lead 指示用 `--force` 合併（決定 117），不 pick 到 release 線
- **日期：** 2026-12-18

## 改動檔案（合併 commit 相對 main）

```
 tools/agent_tab.py      |  64 ++++++++++++++++++++++---------
 tools/test_agent_tab.py | 100 ++++++++++++++++++++++++++++++++++++++++++------
```

根因（swe 查明，見 issue #373）：重現不了。2 次失敗都在新 worktree 建立後 1 分鐘內開 tab，舊版的 30 s 等待與 10 次重試都用完。

修改：

- 等 shell 與 `agent_pane_busy` 的重試共用 1 個總時限，`READY_WAIT` 是 90 s。
- 每次送 `agent start` 前，`process-info` 要連續 3 次可用。總時限內沒有穩定時失敗，不送 `agent start`。
- 失敗訊息加上 `shell_pid`、前景程序群組與前景程序的名稱。名稱只取第 1 個詞，不印參數。

## 檢查程序

1. 合併前確認 PR head 是 `7ada020b`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 等 PR 的 Actions（`linux`、`windows`）都通過。
3. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 375 --force`。
5. 合併後在主 tree 執行 `python3 -I tools/test_agent_tab.py -v`。

只改 `tools/`，執行檔不變，所以不跑 regress。platform 沒有開測試 tab。

## 結果

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. 根因 | issue #373 的留言 | 有推測與證據 |
| 2. 單元測試 | `tools/test_agent_tab.py -v` | `Ran 12 tests`，`OK`（前次 8 個）。新增 `test_shell_late_15s`、`test_busy_12s_then_ok`、`test_shell_never_available_no_start`、`test_no_start_before_stable`，都是 ok |
| 3. 實測 5 個 tab | 引用 PR #375 的內文 | 3 輪共 15 次都是 `AGENT_TAB OK`，每次約 5 s。最後 `tabtest tabs left: 0` |
| PR 的 Actions | `gh pr checks 375` | `linux` pass（2m57s），`windows` pass（1m52s） |
| build、test、clippy | `tools/issue.py merge 375 --force`（platform-merge） | 都通過。lib 883 passed，4 ignored，0 failed（前次 883）。log `docs/test-reports/.merge-PR-375.log` |
| 合併與 push | 同上 | `MERGED PR #375 (DEF-AGENT-TAB-READY-2) as f1ca2f2c; pushed main`。作者都是 `wusung` |

## 其他

- qa 不用實測：只改 `tools/`。
- swe-190 的 worktree 已刪除（分支保留）。它的 scratchpad 沒有 build 產物，不用清理。
