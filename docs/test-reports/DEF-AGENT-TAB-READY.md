# 測試報告：DEF-AGENT-TAB-READY

- **Issue／PR：** issue #343，PR #344（head `1c67a02c`）
- **Review：** PASS（issue #343 lead 留言）
- **合併 commit：** `1e958a78`（`tools/issue.py merge 344 --force`）
- **版號線：** 不屬於任何版本。這是開發工具的修正。lead 同意用 `--force` 跳過版本範圍檢查，不 pick 到 release 線，不列進 0.6.0 的目標任務
- **日期：** 2026-12-18

## 改動檔案（合併 commit 相對 main）

```
 tools/agent_tab.py      | 119 +++++++++++++++++++++++++++---------
 tools/test_agent_tab.py | 156 ++++++++++++++++++++++++++++++++++++++++++++++++
```

根因（swe 查明，見 PR #344）：

- herdr 只在 pane 的前景 process group 只有 shell 時，才讓 `agent start` 在這個 pane 啟動。不符合時回 `agent_pane_busy`。
- 新 tab 的 fish 啟動後約 0.2～1.5 s 內，前景有設定標題的程式與 tide 提示啟動的 process。舊版固定等 1 s，常落在這段時間內。

修正：

- `wait_shell`：每 0.2 s 執行 `herdr pane process-info`，連續 3 次可用才啟動，上限 30 s。
- `start_agent`：回 `agent_pane_busy` 時在同一個 pane 重試，每 1 s 1 次，最多 10 次。
- `tab create` 之後失敗時，只關這次建立的 tab，再印 `AGENT_TAB FAIL`。

## 檢查程序

1. 合併前確認 PR head 是 `1c67a02c`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。PR 的 Actions（`linux`、`windows`）都通過。
2. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
3. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行，再執行 `tools/issue.py merge 344 --force`。
4. 合併後在主 tree 執行 `python3 -I tools/test_agent_tab.py`。

只改 `tools/`，執行檔不變，所以不跑 regress。platform 沒有開測試 tab。

## 結果

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. 根因 | PR #344 的內文 | 見上方的根因 |
| 2. 單元測試 | `python3 -I tools/test_agent_tab.py` | `Ran 8 tests`，`OK` |
| 3. 實測 5 個 tab | 引用 PR #344 的內文 | 5 次都是 `AGENT_TAB OK`，每次約 5 s。最後沒有留下測試 tab |
| 4. PR 的 Actions | `gh pr checks 344` | `linux` pass（3m14s），`windows` pass（1m59s） |
| build、test、clippy | `tools/issue.py merge 344 --force`（platform-merge） | 都通過。lib 824 passed，4 ignored，0 failed（前次 824）。`omniplay` 執行檔 24 passed。log `docs/test-reports/.merge-PR-344.log` |
| 合併與 push | 同上 | `MERGED PR #344 (DEF-AGENT-TAB-READY) as 1e958a78; pushed main`。作者都是 `wusung` |

## 其他

- qa 不用實測：只改 `tools/`。
