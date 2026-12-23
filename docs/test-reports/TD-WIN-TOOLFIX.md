# 測試報告：TD-WIN-TOOLFIX（含 TD-ISSUE-VIEW-BODY）

- **Issue／PR：** issue #500，PR #501（head `7d5bb345`）。issue #486（TD-ISSUE-VIEW-BODY）由本 PR 修正
- **Review：** PASS（head `7d5bb345`）
- **合併 commit：** `a65fdac1`（`tools/issue.py merge 501`）
- **版號線：** v0.13.0（pm 在 `71272b7c` 列入目標任務）
- **日期：** 2026-12-23

## 改動檔案（合併 commit 相對 main）

```
 tools/agent_close.py      | 14 ++++----
 tools/issue.py            | 11 +++++-
 tools/patrol.py           | 28 ++++++++++------
 tools/release.py          | 44 ++++++++++++++----------
 tools/test_agent_close.py | 85 +++++++++++++++++++++++++++++++++++++++++++++++
 tools/test_issue.py       | 25 ++++++++++++--
 tools/test_nflease.py     |  6 ++--
 tools/test_patrol.py      | 42 +++++++++++++++++++++++
 tools/test_release.py     | 74 +++++++++++++++++++++++++++++++++++++----
 9 files changed, 281 insertions(+), 48 deletions(-)
```

- `agent_close.py`、`patrol.py`、`release.py` 讀寫檔案與子程式輸出時，明確用 UTF-8。
- `agent_close.py`、`patrol.py` 的路徑比對接受 `\` 與 `/`。workspace 可以用 `NF_WORKSPACE` 指定，預設 `w1A`。`patrol.py` 的角色檔可以用 `NF_ROLES_FILE` 指定。
- `issue.py view` 改用 `gh issue view --json` 讀內文與全部留言（#486）。輸出不是終端機時，也印出 issue 內文。

## 檢查程序

1. 合併前確認 PR head 是 `7d5bb345`，最新 review 的 head 也是它。分支的基底是新歷史。
2. 用 `git merge-tree` 確認和 main、PR #499 都沒有衝突。
3. pm 在 `71272b7c` 列入目標任務後才合併。沒有用 `--force`。合併順序在 PR #499 之後。
4. 確認 PR 的 Actions 都通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 501`。
6. 合併後在主 tree 用 `python3 -I -B` 執行 PR 改到的 5 個測試檔。
7. 把 `python3 -I tools/issue.py view 486` 的輸出導向檔案。檢查檔案有沒有 issue 內文。

改動只有 `tools/`。`src`、`tests`、`cdm`、`Cargo.*` 沒有改，所以沒有執行 regress 與假資料實測。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| `test_agent_close.py` | 第 6 步 | `Ran 3 tests`，`OK`（新檔） |
| `test_issue.py` | 第 6 步 | `Ran 21 tests`，`OK`（合併前 19 個） |
| `test_nflease.py` | 第 6 步 | `Ran 48 tests`，`OK`（數目不變） |
| `test_patrol.py` | 第 6 步 | `Ran 26 tests`，`OK`（合併前 23 個） |
| `test_release.py` | 第 6 步 | `Ran 29 tests`，`OK`（合併前 27 個） |
| `issue.py view` 導向檔案（#486） | 第 7 步 | 檔案有標題、狀態與 issue 內文（「現象」段落 1 處） |
| build、test、clippy | `tools/issue.py merge 501`（platform-merge） | 都通過。合計 passed 1125＋30＝1155，failed 0（和前次相同）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-501.log` |
| PR 的 Actions | `gh pr checks 501` | `linux` pass（6m38s），`windows` pass（1m55s） |
| main 的 Actions | `gh run view 51368320053` | `linux` success（7m34s），`windows` success（11m16s）。Windows 的 Python tool tests 包含本 PR 的工具，結果 success |
| 合併與 push | 同 build | `MERGED PR #501` 為 `a65fdac1`，已 push main。作者都是 `wusung`。issue #500 已關閉。platform 在測試報告後關閉 #486 |

## 其他

- 合併時 `lowload=1`（`load_max` 16.79）。
- 合併後，主 tree 上所有 agent 用的 `issue.py`、`release.py` 立刻改用新版。
- PR #501 的 windows 檢查是在 PR #499 合併前跑的，沒有 Windows 的 Python 測試。main 的 Actions 才有新步驟。
- swe 與 review 的 tab、worktree 在 home。platform 沒有關，也沒有刪除。
